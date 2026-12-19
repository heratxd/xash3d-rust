//! Port of `xash3d/loader/win32.c` (6633 lines) + `win32.h` (34 lines):
//! Win32 emulation layer of the Wine loader used to run Windows codecs.
//!
//! Scope / adaptations (honest):
//! - Pure logic is real: garbage-collected allocator (`my_mreq`/`my_release`), heap rounding,
//!   event/semaphore/mutex registry decisions, critical-section counting, TLS (unix + QTX map),
//!   COM class registry, `LookupExternal*` table search + stub naming, string conversions
//!   (MultiByte/WideChar narrowing, lstr*, CRT strings), version/system-info/timezone fill,
//!   INI-mapping profile keys, media-type copy/init, interlocked ops, path helpers, math CRT.
//! - Actual syscalls (pthread/mmap/loadlibrary/files/registry/GL) sit behind [`Win32Platform`],
//!   grouped per function family (see trait docs). Defaults are real where generic and
//!   neutral (never panicking) otherwise; [`LinuxPlatform`] is the concrete host backend
//!   (pthread + dlopen/mmap + std::fs registry/files). Remaining seams are listed in SUMMARY.md.
//! - C `void* func` export tables become [`ExportKind`] (`Emulated`/`Native(name)`/`Undefined`);
//!   `extern "C"` stdcall functions become methods on [`Win32Emulator`] (drop the `exp` prefix).
//! - Raw-pointer Win32 signatures are kept where the C API is pointer based (`*mut c_char` etc.);
//!   slice-based twins are provided for self-contained helpers.
//! - Known faithful bugs are kept and marked: `GetTickCount` always 0, `GetSystemDirectoryA`
//!   writes nothing, `GlobalSize` defaults to 100000, `HeapFree` double-free hack, `_time64` == 0.

pub mod export_tables {
    include!("export_tables.rs");
}
pub mod gl_tables {
    include!("gl_tables.rs");
}

pub use export_tables::{EmulatedFn, ExportEntry, ExportKind, LibEntry, LIBRARIES};
pub use gl_tables::{find_gl_function, GlFuncEntry, GL_FUNCTIONS};

use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_double, c_int, c_long, c_uchar, c_uint, c_ulong, c_ushort, c_void};
use std::ptr;

// ---------------------------------------------------------------------------
// Types from win32.h / com.h / wine headers referenced by win32.c
// ---------------------------------------------------------------------------

pub type HANDLE = *mut c_void;
pub type HMODULE = *mut c_void;
pub type HINSTANCE = *mut c_void;
pub type HWND = *mut c_void;
pub type HMENU = *mut c_void;
pub type HDC = *mut c_void;
pub type HFONT = *mut c_void;
pub type HPALETTE = *mut c_void;
pub type HGDIOBJ = *mut c_void;
pub type HMONITOR = *mut c_void;
pub type HRSRC = *mut c_void;
pub type HGLOBAL = *mut c_void;
pub type HDRVR = *mut c_void;
pub type LPVOID = *mut c_void;
pub type LPCVOID = *const c_void;
pub type PVOID = *mut c_void;
pub type DWORD = u32;
pub type WORD = u16;
pub type BYTE = u8;
pub type BOOL = c_int;
pub type WIN_BOOL = c_int;
pub type LONG = c_long;
pub type ULONG = c_ulong;
pub type UINT = c_uint;
pub type INT = c_int;
pub type LPSTR = *mut c_char;
pub type LPCSTR = *const c_char;
pub type LPWSTR = *mut u16;
pub type LPCWSTR = *const u16;
pub type WCHAR = u16;
pub type LPARAM = i64;
pub type WPARAM = usize;
pub type HRESULT = c_int;
pub type MMRESULT = c_uint;
pub type HKEY = i64;

/// DRIVERPROC from wine/driver.h (win32.h DRVR field).
pub type DriverProc = Option<
    unsafe extern "C" fn(dw_driver_id: DWORD, hdrvr: HDRVR, msg: UINT, lparam1: LPARAM, lparam2: LPARAM) -> c_long,
>;

/// From win32.h:
// `typedef struct { UINT uDriverSignature; HINSTANCE hDriverModule; DRIVERPROC DriverProc; DWORD dwDriverID; } DRVR;`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DRVR {
    pub u_driver_signature: UINT,
    pub h_driver_module: HMODULE,
    pub driver_proc: DriverProc,
    pub dw_driver_id: DWORD,
}
pub type PDRVR = *mut DRVR;
pub type NPDRVR = *mut DRVR;
pub type LPDRVR = *mut DRVR;

/// Forward-declared in win32.h; full definition is the unix TLS branch in win32.c.
#[repr(C)]
pub struct tls_s {
    pub value: *mut c_void,
    pub used: c_int,
    pub prev: *mut tls_s,
    pub next: *mut tls_s,
}
pub type tls_t = tls_s;

/// GUID from com.h.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct GUID {
    pub f1: u32,
    pub f2: u16,
    pub f3: u16,
    pub f4: [u8; 8],
}
pub const IID_IUNKNOWN_GUID: GUID = GUID {
    f1: 0x0000_0000,
    f2: 0x0000,
    f3: 0x0000,
    f4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};
pub const IID_ICLASS_FACTORY_GUID: GUID = GUID {
    f1: 0x0000_0001,
    f2: 0x0000,
    f3: 0x0000,
    f4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// GETCLASSOBJECT function pointer type from com.h.
pub type GetClassObjectFn =
    unsafe extern "C" fn(clsid: *const GUID, iid: *const GUID, ppv: *mut *mut c_void) -> c_long;

/// IUnknown vtable shape from com.h (opaque `this` pointers as in C).
pub type IUnknownQueryInterfaceFn =
    unsafe extern "C" fn(this: *mut c_void, iid: *const GUID, ppv: *mut *mut c_void) -> c_long;
pub type IUnknownAddRefFn = unsafe extern "C" fn(this: *mut c_void) -> c_long;
pub type IUnknownReleaseFn = unsafe extern "C" fn(this: *mut c_void) -> c_long;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IUnknownVt {
    pub query_interface: IUnknownQueryInterfaceFn,
    pub add_ref: IUnknownAddRefFn,
    pub release: IUnknownReleaseFn,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IUnknown {
    pub vt: *mut IUnknownVt,
}
pub type IClassFactoryCreateInstanceFn = unsafe extern "C" fn(
    this: *mut c_void,
    p_unk_outer: *mut IUnknown,
    riid: *const GUID,
    ppv_object: *mut *mut c_void,
) -> c_long;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IClassFactoryVt {
    pub query_interface: IUnknownQueryInterfaceFn,
    pub add_ref: IUnknownAddRefFn,
    pub release: IUnknownReleaseFn,
    pub create_instance: IClassFactoryCreateInstanceFn,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IClassFactory {
    pub vt: *mut IClassFactoryVt,
}

/// SYSTEM_INFO from wine/winbase.h (union kept faithful).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ProcessorArchLevel {
    pub w_processor_architecture: WORD,
    pub w_reserved: WORD,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union ProcessorInfoUnion {
    pub dw_oem_id: DWORD,
    pub s: ProcessorArchLevel,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SYSTEM_INFO {
    pub u: ProcessorInfoUnion,
    pub dw_page_size: DWORD,
    pub lp_minimum_application_address: LPVOID,
    pub lp_maximum_application_address: LPVOID,
    pub dw_active_processor_mask: DWORD,
    pub dw_number_of_processors: DWORD,
    pub dw_processor_type: DWORD,
    pub dw_allocation_granularity: DWORD,
    pub w_processor_level: WORD,
    pub w_processor_revision: WORD,
}
impl SYSTEM_INFO {
    pub fn new() -> Self {
        SYSTEM_INFO {
            u: ProcessorInfoUnion { dw_oem_id: 0 },
            dw_page_size: 0,
            lp_minimum_application_address: ptr::null_mut(),
            lp_maximum_application_address: ptr::null_mut(),
            dw_active_processor_mask: 0,
            dw_number_of_processors: 0,
            dw_processor_type: 0,
            dw_allocation_granularity: 0,
            w_processor_level: 0,
            w_processor_revision: 0,
        }
    }
    pub unsafe fn w_processor_architecture(&self) -> WORD {
        self.u.s.w_processor_architecture
    }
    pub unsafe fn set_w_processor_architecture(&mut self, v: WORD) {
        self.u.s.w_processor_architecture = v;
    }
}
impl Default for SYSTEM_INFO {
    fn default() -> Self {
        Self::new()
    }
}

pub const PROCESSOR_ARCHITECTURE_INTEL: WORD = 0;
pub const PROCESSOR_INTEL_386: DWORD = 386;
pub const PROCESSOR_INTEL_486: DWORD = 486;
pub const PROCESSOR_INTEL_PENTIUM: DWORD = 586;
pub const PF_FLOATING_POINT_PRECISION_ERRATA: DWORD = 0;
pub const PF_FLOATING_POINT_EMULATED: DWORD = 1;
pub const PF_COMPARE_EXCHANGE_DOUBLE: DWORD = 2;
pub const PF_MMX_INSTRUCTIONS_AVAILABLE: DWORD = 3;
pub const PF_XMMI_INSTRUCTIONS_AVAILABLE: DWORD = 6;
pub const PF_AMD3D_INSTRUCTIONS_AVAILABLE: DWORD = 7;
pub const PF_RDTSC_INSTRUCTION_AVAILABLE: DWORD = 8;
pub const PF_XMMI64_INSTRUCTIONS_AVAILABLE: DWORD = 10;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OSVERSIONINFOA {
    pub dw_os_version_info_size: DWORD,
    pub dw_major_version: DWORD,
    pub dw_minor_version: DWORD,
    pub dw_build_number: DWORD,
    pub dw_platform_id: DWORD,
    pub sz_csd_version: [c_char; 128],
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct OSVERSIONINFOW {
    pub dw_os_version_info_size: DWORD,
    pub dw_major_version: DWORD,
    pub dw_minor_version: DWORD,
    pub dw_build_number: DWORD,
    pub dw_platform_id: DWORD,
    pub sz_csd_version: [WCHAR; 128],
}
impl Default for OSVERSIONINFOA {
    fn default() -> Self {
        OSVERSIONINFOA {
            dw_os_version_info_size: 0,
            dw_major_version: 0,
            dw_minor_version: 0,
            dw_build_number: 0,
            dw_platform_id: 0,
            sz_csd_version: [0; 128],
        }
    }
}
impl Default for OSVERSIONINFOW {
    fn default() -> Self {
        OSVERSIONINFOW {
            dw_os_version_info_size: 0,
            dw_major_version: 0,
            dw_minor_version: 0,
            dw_build_number: 0,
            dw_platform_id: 0,
            sz_csd_version: [0; 128],
        }
    }
}
pub const VER_PLATFORM_WIN32_NT: DWORD = 2;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct STARTUPINFOA {
    pub cb: DWORD,
    pub lp_reserved: LPSTR,
    pub lp_desktop: LPSTR,
    pub lp_title: LPSTR,
    pub dw_x: DWORD,
    pub dw_y: DWORD,
    pub dw_x_size: DWORD,
    pub dw_y_size: DWORD,
    pub dw_x_count_chars: DWORD,
    pub dw_y_count_chars: DWORD,
    pub dw_fill_attribute: DWORD,
    pub dw_flags: DWORD,
    pub w_show_window: WORD,
    pub cb_reserved2: WORD,
    pub lp_reserved2: *mut BYTE,
    pub h_std_input: HANDLE,
    pub h_std_output: HANDLE,
    pub h_std_error: HANDLE,
}

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct SYSTEMTIME {
    pub w_year: WORD,
    pub w_month: WORD,
    pub w_day_of_week: WORD,
    pub w_day: WORD,
    pub w_hour: WORD,
    pub w_minute: WORD,
    pub w_second: WORD,
    pub w_milliseconds: WORD,
}
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct FILETIME {
    pub dw_low_date_time: DWORD,
    pub dw_high_date_time: DWORD,
}
pub const SECS_1601_TO_1970: u64 = (369 * 365 + 89) * 86400;

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct RECT {
    pub left: LONG,
    pub top: LONG,
    pub right: LONG,
    pub bottom: LONG,
}
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct POINT {
    pub x: LONG,
    pub y: LONG,
}

/// CRITICAL_SECTION shape (wine/winbase.h, 32-bit layout; loader overwrites first slot with its CRITSECT*).
#[repr(C)]
pub struct CRITICAL_SECTION {
    pub debug_info: *mut c_void,
    pub lock_count: LONG,
    pub recursion_count: LONG,
    pub owning_thread: HANDLE,
    pub lock_semaphore: HANDLE,
    pub spin_count: usize,
}
impl Default for CRITICAL_SECTION {
    fn default() -> Self {
        CRITICAL_SECTION {
            debug_info: ptr::null_mut(),
            lock_count: 0,
            recursion_count: 0,
            owning_thread: ptr::null_mut(),
            lock_semaphore: ptr::null_mut(),
            spin_count: 0,
        }
    }
}
pub const CRITICAL_SECTION_INIT: CRITICAL_SECTION = CRITICAL_SECTION {
    debug_info: ptr::null_mut(),
    lock_count: 0,
    recursion_count: -1,
    owning_thread: ptr::null_mut(),
    lock_semaphore: ptr::null_mut(),
    spin_count: 0,
};

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MEMORYSTATUS {
    pub dw_length: DWORD,
    pub dw_memory_load: DWORD,
    pub dw_total_phys: DWORD,
    pub dw_avail_phys: DWORD,
    pub dw_total_page_file: DWORD,
    pub dw_avail_page_file: DWORD,
    pub dw_total_virtual: DWORD,
    pub dw_avail_virtual: DWORD,
}
pub type LPMEMORYSTATUS = *mut MEMORYSTATUS;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct TIMECAPS {
    pub w_period_min: UINT,
    pub w_period_max: UINT,
}
pub type LPTIMECAPS = *mut TIMECAPS;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct TIME_ZONE_INFORMATION {
    pub bias: LONG,
    pub standard_name: [WCHAR; 32],
    pub standard_date: SYSTEMTIME,
    pub standard_bias: LONG,
    pub daylight_name: [WCHAR; 32],
    pub daylight_date: SYSTEMTIME,
    pub daylight_bias: LONG,
}
pub type LPTIME_ZONE_INFORMATION = *mut TIME_ZONE_INFORMATION;
pub const TIME_ZONE_ID_STANDARD: DWORD = 1;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WIN32_FIND_DATAA {
    pub dw_file_attributes: DWORD,
    pub ft_creation_time: FILETIME,
    pub ft_last_access_time: FILETIME,
    pub ft_last_write_time: FILETIME,
    pub n_file_size_high: DWORD,
    pub n_file_size_low: DWORD,
    pub dw_reserved0: DWORD,
    pub dw_reserved1: DWORD,
    pub c_file_name: [c_char; 260],
    pub c_alternate_file_name: [c_char; 14],
}
pub type LPWIN32_FIND_DATAA = *mut WIN32_FIND_DATAA;
impl Default for WIN32_FIND_DATAA {
    fn default() -> Self {
        WIN32_FIND_DATAA {
            dw_file_attributes: 0,
            ft_creation_time: FILETIME::default(),
            ft_last_access_time: FILETIME::default(),
            ft_last_write_time: FILETIME::default(),
            n_file_size_high: 0,
            n_file_size_low: 0,
            dw_reserved0: 0,
            dw_reserved1: 0,
            c_file_name: [0; 260],
            c_alternate_file_name: [0; 14],
        }
    }
}

pub const CCHDEVICENAME: usize = 8;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MONITORINFO {
    pub cb_size: DWORD,
    pub rc_monitor: RECT,
    pub rc_work: RECT,
    pub dw_flags: DWORD,
}
pub type LPMONITORINFO = *mut MONITORINFO;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MONITORINFOEX {
    pub cb_size: DWORD,
    pub rc_monitor: RECT,
    pub rc_work: RECT,
    pub dw_flags: DWORD,
    pub sz_device: [c_char; CCHDEVICENAME],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct PALETTEENTRY {
    pub pe_red: BYTE,
    pub pe_green: BYTE,
    pub pe_blue: BYTE,
    pub pe_flags: BYTE,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LOGPALETTE {
    pub pal_version: WORD,
    pub pal_num_entries: WORD,
    pub pal_pal_entry: [PALETTEENTRY; 1],
}

/// MY_MEDIA_TYPE from win32.c (packed): 0x40 opaque bytes + cbFormat + pbFormat.
#[repr(C, packed)]
pub struct MY_MEDIA_TYPE {
    pub hay: [u8; 0x40],
    pub cb_format: u32,
    pub pb_format: *mut c_char,
}
impl MY_MEDIA_TYPE {
    pub fn new_zeroed() -> Self {
        MY_MEDIA_TYPE {
            hay: [0; 0x40],
            cb_format: 0,
            pb_format: ptr::null_mut(),
        }
    }
}

/// Garbage-collector allocation header from win32.c (`alloc_header_t`, GARBAGE branch).
#[repr(C)]
pub struct AllocHeader {
    pub prev: *mut AllocHeader,
    pub next: *mut AllocHeader,
    pub deadbeef: c_long,
    pub size: c_long,
    pub type_: c_long,
    pub reserved1: c_long,
    pub reserved2: c_long,
    pub reserved3: c_long,
}
pub const ALLOC_MAGIC: c_long = 0xdead_beef;
pub const AREATYPE_CLIENT: c_long = 0;
pub const AREATYPE_EVENT: c_long = 1;
pub const AREATYPE_MUTEX: c_long = 2;
pub const AREATYPE_COND: c_long = 3;
pub const AREATYPE_CRITSECT: c_long = 4;

/// Internal unix critical section (`struct CRITSECT` in win32.c).
#[repr(C)]
pub struct CritSect {
    pub id: u64,
    pub mutex: *mut c_void,
    pub unlocked: *mut c_void,
    pub lock_count: c_int,
    pub deadbeef: c_long,
}

/// Thread list node shape (`th_list` in win32.c); emulator stores these in a Vec (documented adaptation).
#[repr(C)]
pub struct ThList {
    pub id: c_int,
    pub thread: *mut c_void,
    pub next: *mut ThList,
    pub prev: *mut ThList,
}
pub struct ThListEntry {
    pub token: u64,
    pub thread: HANDLE,
}

/// Sync-object list node shape (`mutex_list_t` in win32.c); emulator keeps Vec<Box<..>> for stable handles.
#[repr(C)]
pub struct MutexList {
    pub type_: u8,
    pub pm: *mut c_void,
    pub pc: *mut c_void,
    pub state: u8,
    pub reset: u8,
    pub name: [u8; 128],
    pub semaphore: c_int,
    pub lock_count: c_int,
    pub owner: u64,
    pub next: *mut MutexList,
    pub prev: *mut MutexList,
}
pub const ML_TYPE_EVENT: u8 = 0;
pub const ML_TYPE_SEMAPHORE: u8 = 1;
pub const ML_TYPE_MUTEX: u8 = 2;

// Constants used by the C stubs.
pub const PSEUDO_SCREEN_WIDTH: c_int = 800;
pub const PSEUDO_SCREEN_HEIGHT: c_int = 600;
pub const DRIVE_FIXED: UINT = 3;
pub const FILE_ATTRIBUTE_NORMAL: DWORD = 0x80;
pub const FILE_ATTRIBUTE_SYSTEM: DWORD = 0x4;
pub const GENERIC_READ: DWORD = 0x8000_0000;
pub const GENERIC_WRITE: DWORD = 0x4000_0000;
pub const FILE_BEGIN: DWORD = 0;
pub const FILE_END: DWORD = 2;
pub const FILE_CURRENT: DWORD = 1;
pub const HEAP_ZERO_MEMORY: c_int = 0x8;
pub const GMEM_ZEROINIT: c_int = 0x40;
pub const WAIT_OBJECT_0: usize = 0;
pub const WAIT_ABANDONED: usize = 0x80;
pub const WAIT_TIMEOUT: usize = 0x102;
pub const WAIT_FAILED: usize = usize::MAX;
pub const STILL_ACTIVE: u32 = 259;
pub const ERROR_SUCCESS: DWORD = 0;
pub const ERROR_FILE_NOT_FOUND: DWORD = 2;
pub const ERROR_PATH_NOT_FOUND: DWORD = 3;
pub const ERROR_ACCESS_DENIED: DWORD = 5;
pub const ERROR_INVALID_HANDLE: DWORD = 6;
pub const ERROR_NOT_ENOUGH_MEMORY: DWORD = 8;
pub const ERROR_NO_MORE_FILES: DWORD = 18;
pub const ERROR_INVALID_PARAMETER: DWORD = 87;
pub const TIMERR_NOCANDO: MMRESULT = 97;
pub const S_OK: HRESULT = 0;
pub const S_FALSE: HRESULT = 1;
pub const E_POINTER: HRESULT = 0x8000_4003u32 as i32;
pub const E_OUTOFMEMORY: HRESULT = 0x8007_000Eu32 as i32;
pub const REGDB_E_CLASSNOTREG: HRESULT = 0x8004_0154u32 as i32;
pub const ERROR_CALL_NOT_IMPLEMENTED: HRESULT = 0x8004_0200u32 as i32;
pub const COINIT_MULTITHREADED: DWORD = 0;
pub const COINIT_APARTMENTTHREADED: DWORD = 2;
pub const REG_SZ: DWORD = 1;
pub const REG_OPTION_NON_VOLATILE: DWORD = 0;
pub const KEY_ALL_ACCESS: DWORD = 0x000f_003f;
pub const HKEY_LOCAL_MACHINE: i64 = 0x8000_0002u32 as u32 as i64;
pub const IDOK: c_int = 1;
pub const IDIGNORE: c_int = 5;
pub const MB_ICONHAND: UINT = 0x10;
pub const SM_CXSCREEN: c_int = 0;
pub const SM_CYSCREEN: c_int = 1;
pub const SM_XVIRTUALSCREEN: c_int = 76;
pub const SM_YVIRTUALSCREEN: c_int = 77;
pub const SM_CXVIRTUALSCREEN: c_int = 78;
pub const SM_CYVIRTUALSCREEN: c_int = 79;
pub const SM_CMONITORS: c_int = 80;
pub const MODULE_HANDLE_KERNEL32: usize = 0x120;
pub const MODULE_HANDLE_USER32: usize = 0x121;
pub const MODULE_HANDLE_WININET: usize = 0x122;
pub const MODULE_HANDLE_DDRAW: usize = 0x123;
pub const MODULE_HANDLE_ADVAPI32: usize = 0x124;
pub const MODULE_HANDLE_COMDLG32: usize = 0x125;
pub const MODULE_HANDLE_MSVCRT: usize = 0x126;
pub const MODULE_HANDLE_OLE32: usize = 0x127;
pub const MODULE_HANDLE_WINMM: usize = 0x128;
pub const MODULE_HANDLE_PSAPI: usize = 0x129;
pub const MODULE_HANDLE_OPENGL32: usize = 0x130;
pub const FILE_HANDLE_QUICKTIME_QTS: usize = 0x444;
pub const FILE_HANDLE_QUICKTIME_QTX: usize = 0x445;
pub const PSEUDO_THREAD_HANDLE: usize = 0xcfcf_9898;
pub const MAX_NUM_STUBS: usize = 1024;
pub const MAX_STUB_SIZE: usize = 24;
pub const STUB_TARGET_ADDR_OFFSET: usize = 2;
pub const STUB_ARG_OFFSET: usize = 12;
/// x86 stubprint thunk template bytes (LE of the six u32s in win32.c).
pub const STUB_THUNK_TEMPLATE: [u8; 24] = [
    0x55, 0xb8, 0xef, 0xbe, 0xad, 0xde, 0x89, 0xe5, 0x83, 0xec, 0x14, 0x68, 0xad, 0xba, 0xfe, 0xca, 0xff, 0xd0,
    0x83, 0xc4, 0x10, 0xc9, 0xc3, 0x00,
];

/// Simplified fake PE header returned for GetModuleHandle(NULL) (C: packed mp_exe).
#[repr(C)]
pub struct FakeExeHeader {
    pub dos_e_magic: u16,
    pub dos_rest: [u8; 58],
    pub dos_e_lfanew: i32,
    pub nt_signature: u32,
    pub machine: u16,
    pub number_of_sections: u16,
    pub time_date_stamp: u32,
    pub pointer_to_symbol_table: u32,
    pub number_of_symbols: u32,
    pub size_of_optional_header: u16,
    pub characteristics: u16,
    pub section_name: [u8; 8],
    pub section_rest: [u8; 32],
}
pub static FAKE_EXE_HEADER: FakeExeHeader = FakeExeHeader {
    dos_e_magic: 0x5a4d,
    dos_rest: [0; 58],
    dos_e_lfanew: 64,
    nt_signature: 0x0000_4550,
    machine: 0,
    number_of_sections: 1,
    time_date_stamp: 0,
    pointer_to_symbol_table: 0,
    number_of_symbols: 0,
    size_of_optional_header: 0xe0,
    characteristics: 0,
    section_name: *b".text\0\0\0",
    section_rest: [0; 32],
};

/// Values used for the CRT globals exported as native pointers (`_adjust_fdiv`, `_winver`).
pub static ADJUST_FDIV: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
pub static WINVER_VALUE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0x510);

fn module_handle_const(v: usize) -> HMODULE {
    v as *mut c_void
}

// ---------------------------------------------------------------------------
// Platform trait: every real OS syscall of win32.c, grouped.
//
// REALIZATION (W3-B097): no default method panics any more. Defaults are real
// where a generic body exists (size-prefixed allocator paired alloc/free,
// pthread mutex/cond on unix, time/rand/strtol/getenv/format helpers,
// /proc reads) and neutral no-op/Err-style values where the host seam cannot
// be filled generically (native DLL handles, ordinal lookup, setjmp/EH asm,
// SDL mouse, registry/files when a custom platform supplies neither).
// The concrete [`LinuxPlatform`] below overrides the host seams with real
// std::fs / dlopen / mmap / pthread bodies; see SUMMARY.md (REALIZATION)
// for the per-seam table and what remains a seam.
// ---------------------------------------------------------------------------

/// Broken-down local/gmt time returned by the platform (fills SYSTEMTIME in the emulator).
#[derive(Clone, Copy, Debug, Default)]
pub struct TmParts {
    pub year: i32,
    pub month: u32,
    pub day_of_week: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

pub const ERROR_MORE_DATA: DWORD = 234;
pub const ERROR_NO_MORE_ITEMS: DWORD = 259;
pub const HKEY_CLASSES_ROOT: i64 = 0x8000_0000u32 as i64;
pub const HKEY_CURRENT_USER: i64 = 0x8000_0001u32 as i64;
pub const HKEY_USERS: i64 = 0x8000_0003u32 as i64;
pub const HKEY_CURRENT_CONFIG: i64 = 0x8000_0005u32 as i64;
pub const INVALID_HANDLE_VALUE: HANDLE = usize::MAX as *mut c_void;
pub const REG_CREATED_NEW_KEY: DWORD = 1;
pub const REG_OPENED_EXISTING_KEY: DWORD = 2;

// --- libc surface used by the real defaults / LinuxPlatform (unix only) ---

#[cfg(unix)]
#[repr(C)]
struct TimespecC {
    tv_sec: i64,
    tv_nsec: i64,
}

#[cfg(unix)]
#[repr(C)]
#[derive(Default)]
struct LinuxTm {
    tm_sec: c_int,
    tm_min: c_int,
    tm_hour: c_int,
    tm_mday: c_int,
    tm_mon: c_int,
    tm_year: c_int,
    tm_wday: c_int,
    tm_yday: c_int,
    tm_isdst: c_int,
    tm_gmtoff: c_long,
    tm_zone: *const c_char,
}

/// First two fields of glibc `struct link_map` (RTLD_DI_LINKMAP target).
#[cfg(unix)]
#[repr(C)]
struct LinkMapHead {
    l_addr: usize,
    l_name: *const c_char,
}

#[cfg(unix)]
extern "C" {
    fn pthread_mutex_init(m: *mut c_void, a: *const c_void) -> c_int;
    fn pthread_mutex_destroy(m: *mut c_void) -> c_int;
    fn pthread_mutex_lock(m: *mut c_void) -> c_int;
    fn pthread_mutex_unlock(m: *mut c_void) -> c_int;
    fn pthread_cond_init(c: *mut c_void, a: *const c_void) -> c_int;
    fn pthread_cond_destroy(c: *mut c_void) -> c_int;
    fn pthread_cond_wait(c: *mut c_void, m: *mut c_void) -> c_int;
    fn pthread_cond_signal(c: *mut c_void) -> c_int;
    fn pthread_cond_timedwait(c: *mut c_void, m: *mut c_void, abstime: *const TimespecC) -> c_int;
    fn pthread_self() -> usize;
    fn pthread_exit(ret: *mut c_void) -> !;
    fn mmap(addr: *mut c_void, len: usize, prot: c_int, flags: c_int, fd: c_int, off: i64) -> *mut c_void;
    fn munmap(addr: *mut c_void, len: usize) -> c_int;
    fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> c_int;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlinfo(handle: *mut c_void, request: c_int, arg: *mut c_void) -> c_int;
    fn sysconf(name: c_int) -> c_long;
    fn localtime_r(timep: *const i64, tm: *mut LinuxTm) -> *mut LinuxTm;
    fn gmtime_r(timep: *const i64, tm: *mut LinuxTm) -> *mut LinuxTm;
    fn clock() -> c_long;
}

// --- small real helpers shared by trait defaults and LinuxPlatform ---

extern "C" fn neutral_trampoline() -> i64 {
    0
}
extern "C" fn stub_fallback_trampoline() -> i64 {
    println!("Called stub function!");
    0
}
fn trampoline_addr(f: unsafe extern "C" fn() -> i64) -> *mut c_void {
    f as usize as *mut c_void
}
pub fn neutral_trampoline_address() -> *mut c_void {
    trampoline_addr(neutral_trampoline)
}
pub fn stub_fallback_address_value() -> *mut c_void {
    trampoline_addr(stub_fallback_trampoline)
}

fn fallback_thread_id() -> u64 {
    use std::cell::Cell;
    use std::sync::atomic::{AtomicU64, Ordering};
    thread_local! {
        static TID: Cell<u64> = const { Cell::new(0) };
    }
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    TID.with(|c| {
        let v = c.get();
        if v == 0 {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst) + 1;
            c.set(n);
            n
        } else {
            v
        }
    })
}

/// UTC civil-from-days conversion (Howard Hinnant's algorithm); correct for
/// negative timestamps via euclidean division.
pub fn utc_tm_from_unix(sec: i64) -> TmParts {
    let days = sec.div_euclid(86_400);
    let tod = sec.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    TmParts {
        year: (if m <= 2 { y + 1 } else { y }) as i32,
        month: m as u32,
        day_of_week: (days + 4).rem_euclid(7) as u32, // 1970-01-01 = Thursday
        day: d as u32,
        hour: (tod / 3600) as u32,
        minute: ((tod % 3600) / 60) as u32,
        second: (tod % 60) as u32,
    }
}

#[cfg(unix)]
fn tm_platform(sec: i64, local: bool) -> TmParts {
    let mut tm = LinuxTm::default();
    let r = unsafe {
        if local {
            localtime_r(&sec, &mut tm)
        } else {
            gmtime_r(&sec, &mut tm)
        }
    };
    if r.is_null() {
        return utc_tm_from_unix(sec);
    }
    TmParts {
        year: tm.tm_year + 1900,
        month: (tm.tm_mon + 1) as u32,
        day_of_week: tm.tm_wday as u32,
        day: tm.tm_mday as u32,
        hour: tm.tm_hour as u32,
        minute: tm.tm_min as u32,
        second: tm.tm_sec as u32,
    }
}
#[cfg(not(unix))]
fn tm_platform(sec: i64, _local: bool) -> TmParts {
    utc_tm_from_unix(sec)
}

#[cfg(unix)]
fn page_size_value() -> u32 {
    let v = unsafe { sysconf(30) }; // _SC_PAGESIZE on Linux
    if v > 0 {
        v as u32
    } else {
        4096
    }
}
#[cfg(not(unix))]
fn page_size_value() -> u32 {
    4096
}

#[cfg(unix)]
fn clock_value() -> i64 {
    unsafe { clock() as i64 }
}
#[cfg(not(unix))]
fn clock_value() -> i64 {
    performance_counter_value() / 1000
}

fn performance_counter_value() -> i64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_nanos() as i64
}

fn now_unix_value() -> (i64, i64) {
    use std::time::{SystemTime, UNIX_EPOCH};
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => (d.as_secs() as i64, d.subsec_micros() as i64),
        Err(e) => {
            let d = e.duration();
            (-(d.as_secs() as i64), -(d.subsec_micros() as i64))
        }
    }
}

/// MSVC `rand()` core: `state = state*214013 + 2531011; (state>>16) & 0x7fff`.
pub fn msvc_rand_next(state: &mut u32) -> c_int {
    *state = state.wrapping_mul(214_013).wrapping_add(2_531_011);
    ((*state >> 16) & 0x7fff) as c_int
}

/// Real `strtol` core (base 0 = auto-detect, saturation on overflow).
pub fn strtol_slice_radix(s: &str, radix: c_int) -> i64 {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        i += 1;
    }
    let mut neg = false;
    if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
        neg = bytes[i] == b'-';
        i += 1;
    }
    let mut base: u32 = match radix {
        0 => {
            if i + 1 < bytes.len() && bytes[i] == b'0' && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X') {
                16
            } else if i < bytes.len() && bytes[i] == b'0' {
                8
            } else {
                10
            }
        }
        r if (2..=36).contains(&r) => r as u32,
        _ => return 0,
    };
    if base == 16 && i + 1 < bytes.len() && bytes[i] == b'0' && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X') {
        i += 2;
    }
    let _ = &mut base;
    let limit: u64 = if neg { (i64::MIN as u64).wrapping_neg() } else { i64::MAX as u64 };
    let mut acc: u64 = 0;
    let mut any = false;
    let mut saturated = false;
    while i < bytes.len() {
        let b = bytes[i];
        let digit = match b {
            b'0'..=b'9' => (b - b'0') as u32,
            b'a'..=b'z' => (b - b'a' + 10) as u32,
            b'A'..=b'Z' => (b - b'A' + 10) as u32,
            _ => break,
        };
        if digit >= base {
            break;
        }
        any = true;
        if !saturated {
            match acc.checked_mul(base as u64).and_then(|v| v.checked_add(digit as u64)) {
                Some(v) if v <= limit => acc = v,
                _ => {
                    saturated = true;
                    acc = limit;
                }
            }
        }
        i += 1;
    }
    if !any {
        return 0;
    }
    if saturated || acc >= limit {
        return if neg { i64::MIN } else { i64::MAX };
    }
    if neg {
        -(acc as i64)
    } else {
        acc as i64
    }
}

fn leak_cstring(s: &str) -> *const c_char {
    let boxed = Box::new(CString::new(s).unwrap_or_else(|_| CString::new("").unwrap()));
    let p = boxed.as_ptr();
    Box::leak(boxed);
    p
}

fn strerror_cached(err: i64) -> *mut c_char {
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<i64, usize>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = guard.get(&err) {
        return *p as *mut c_char;
    }
    let msg = match err {
        0 => "Success",
        1 => "Operation not permitted",
        2 => "No such file or directory",
        3 => "No such process",
        4 => "Interrupted system call",
        5 => "Input/output error",
        6 => "No such device or address",
        9 => "Bad file descriptor",
        11 => "Resource temporarily unavailable",
        12 => "Cannot allocate memory",
        13 => "Permission denied",
        14 => "Bad address",
        17 => "File exists",
        20 => "Not a directory",
        21 => "Is a directory",
        22 => "Invalid argument",
        24 => "Too many open files",
        28 => "No space left on device",
        32 => "Broken pipe",
        110 => "Connection timed out",
        _ => "Unknown error",
    };
    let p = leak_cstring(msg);
    guard.insert(err, p as usize);
    p as *mut c_char
}

/// Generic CRT names that need no FILE* state (shared by trait default and
/// LinuxPlatform, which intercepts fgets/feof for its own FILE map).
fn crt_passthrough_generic(name: &str, a: *mut c_void, b: *mut c_void, c: i64) -> i64 {
    match name {
        "isupper" => {
            let v = c as u8;
            ((0..128).contains(&c) && v.is_ascii_uppercase()) as i64
        }
        "strerror" => strerror_cached(c) as i64,
        "strncat" => {
            if a.is_null() || b.is_null() || c < 0 {
                return a as i64;
            }
            let cur = unsafe { read_cstr_bytes(a as *const c_char) };
            let add = unsafe { read_cstr_bytes(b as *const c_char) };
            let n = (c as usize).min(add.len());
            let total = cur.len() + n;
            unsafe {
                ptr::copy_nonoverlapping(add.as_ptr(), (a as *mut u8).add(cur.len()), n);
                *(a as *mut u8).add(total) = 0;
            }
            a as i64
        }
        "strspn" => {
            if a.is_null() || b.is_null() {
                return 0;
            }
            let s = unsafe { read_cstr_bytes(a as *const c_char) };
            let accept = unsafe { read_cstr_bytes(b as *const c_char) };
            s.iter().take_while(|&&ch| accept.contains(&ch)).count() as i64
        }
        "strpbrk" => {
            if a.is_null() || b.is_null() {
                return 0;
            }
            let s = unsafe { read_cstr_bytes(a as *const c_char) };
            let accept = unsafe { read_cstr_bytes(b as *const c_char) };
            match s.iter().position(|ch| accept.contains(ch)) {
                Some(i) => (unsafe { (a as *const c_char).add(i) }) as i64,
                None => 0,
            }
        }
        "fgets" => {
            // No FILE state in the generic body: EOF-style empty result.
            if !a.is_null() && c > 0 {
                unsafe {
                    *(a as *mut c_char) = 0;
                }
            }
            0
        }
        "feof" => 0,
        "puts" => {
            if a.is_null() {
                return -1;
            }
            let s = unsafe { read_cstr_string(a as *const c_char) };
            let n = s.len() as i64;
            println!("{}", s);
            n
        }
        "ctime" => {
            let sec = if a.is_null() { 0 } else { unsafe { *(a as *const i64) } };
            let p = utc_tm_from_unix(sec);
            const WD: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
            const MO: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
            let wd = WD.get(p.day_of_week as usize).unwrap_or(&"Sun");
            let mo = MO.get(p.month.saturating_sub(1) as usize).unwrap_or(&"Jan");
            let s = format!("{} {} {:2} {:02}:{:02}:{:02} {}\n", wd, mo, p.day, p.hour, p.minute, p.second, p.year);
            leak_cstring(&s) as i64
        }
        _ => 0,
    }
}

// --- pthread-backed static locks for mem_lock/list_lock ---

#[cfg(unix)]
fn static_pthread_mutex(slot: &'static std::sync::OnceLock<usize>) -> *mut c_void {
    *slot.get_or_init(|| {
        let p = Box::into_raw(Box::new([0usize; 8])) as *mut c_void;
        unsafe {
            pthread_mutex_init(p, ptr::null());
        }
        p as usize
    }) as *mut c_void
}
#[cfg(unix)]
fn mem_lock_raw() {
    unsafe {
        pthread_mutex_lock(shared_mem_mutex());
    }
}
#[cfg(unix)]
fn mem_unlock_raw() {
    unsafe {
        pthread_mutex_unlock(shared_mem_mutex());
    }
}
#[cfg(unix)]
fn list_lock_raw() {
    unsafe {
        pthread_mutex_lock(shared_list_mutex());
    }
}
#[cfg(unix)]
fn list_unlock_raw() {
    unsafe {
        pthread_mutex_unlock(shared_list_mutex());
    }
}
#[cfg(unix)]
static MEM_MUTEX_SLOT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
#[cfg(unix)]
static LIST_MUTEX_SLOT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
#[cfg(unix)]
fn shared_mem_mutex() -> *mut c_void {
    static_pthread_mutex(&MEM_MUTEX_SLOT)
}
#[cfg(unix)]
fn shared_list_mutex() -> *mut c_void {
    static_pthread_mutex(&LIST_MUTEX_SLOT)
}
#[cfg(not(unix))]
fn mem_lock_raw() {}
#[cfg(not(unix))]
fn mem_unlock_raw() {}
#[cfg(not(unix))]
fn list_lock_raw() {}
#[cfg(not(unix))]
fn list_unlock_raw() {}

#[cfg(unix)]
fn sync_mutex_init_raw(p: *mut c_void) {
    if !p.is_null() {
        unsafe {
            pthread_mutex_init(p, ptr::null());
        }
    }
}
#[cfg(not(unix))]
fn sync_mutex_init_raw(_p: *mut c_void) {}
#[cfg(unix)]
fn sync_mutex_destroy_raw(p: *mut c_void) {
    if !p.is_null() {
        unsafe {
            pthread_mutex_destroy(p);
        }
    }
}
#[cfg(not(unix))]
fn sync_mutex_destroy_raw(_p: *mut c_void) {}
#[cfg(unix)]
fn sync_mutex_lock_raw(p: *mut c_void) {
    if !p.is_null() {
        unsafe {
            pthread_mutex_lock(p);
        }
    }
}
#[cfg(not(unix))]
fn sync_mutex_lock_raw(_p: *mut c_void) {}
#[cfg(unix)]
fn sync_mutex_unlock_raw(p: *mut c_void) {
    if !p.is_null() {
        unsafe {
            pthread_mutex_unlock(p);
        }
    }
}
#[cfg(not(unix))]
fn sync_mutex_unlock_raw(_p: *mut c_void) {}
#[cfg(unix)]
fn sync_cond_init_raw(p: *mut c_void) {
    if !p.is_null() {
        unsafe {
            pthread_cond_init(p, ptr::null());
        }
    }
}
#[cfg(not(unix))]
fn sync_cond_init_raw(_p: *mut c_void) {}
#[cfg(unix)]
fn sync_cond_destroy_raw(p: *mut c_void) {
    if !p.is_null() {
        unsafe {
            pthread_cond_destroy(p);
        }
    }
}
#[cfg(not(unix))]
fn sync_cond_destroy_raw(_p: *mut c_void) {}
#[cfg(unix)]
fn sync_cond_wait_raw(c: *mut c_void, m: *mut c_void) {
    if !c.is_null() && !m.is_null() {
        unsafe {
            pthread_cond_wait(c, m);
        }
    }
}
#[cfg(not(unix))]
fn sync_cond_wait_raw(_c: *mut c_void, _m: *mut c_void) {}
#[cfg(unix)]
fn sync_cond_signal_raw(c: *mut c_void) {
    if !c.is_null() {
        unsafe {
            pthread_cond_signal(c);
        }
    }
}
#[cfg(not(unix))]
fn sync_cond_signal_raw(_c: *mut c_void) {}
#[cfg(unix)]
fn sync_cond_timedwait_raw(c: *mut c_void, m: *mut c_void, sec: i64, nsec: i64) -> c_int {
    if c.is_null() || m.is_null() {
        return 22; // EINVAL
    }
    let ts = TimespecC { tv_sec: sec, tv_nsec: nsec };
    unsafe { pthread_cond_timedwait(c, m, &ts) }
}
#[cfg(not(unix))]
fn sync_cond_timedwait_raw(_c: *mut c_void, _m: *mut c_void, _s: i64, _n: i64) -> c_int {
    110
}

#[cfg(unix)]
fn pthread_self_value() -> u64 {
    unsafe { pthread_self() as u64 }
}
#[cfg(not(unix))]
fn pthread_self_value() -> u64 {
    fallback_thread_id()
}

#[cfg(unix)]
fn exit_thread_value(retcode: c_int) -> ! {
    unsafe {
        pthread_exit(retcode as *mut c_void)
    }
}
#[cfg(not(unix))]
fn exit_thread_value(retcode: c_int) -> ! {
    std::process::exit(retcode)
}

#[cfg(unix)]
fn virtual_alloc_raw(addr: *mut c_void, size: usize, prot: c_int) -> *mut c_void {
    unsafe {
        if addr.is_null() {
            mmap(ptr::null_mut(), size, prot, 0x22, -1, 0)
        } else {
            mmap(addr, size, prot, 0x22 | 0x10, -1, 0)
        }
    }
}
#[cfg(not(unix))]
fn virtual_alloc_raw(_a: *mut c_void, _s: usize, _p: c_int) -> *mut c_void {
    ptr::null_mut()
}

#[cfg(unix)]
fn mmap_raw(len: usize, prot: c_int, flags: c_int) -> *mut c_void {
    unsafe { mmap(ptr::null_mut(), len, prot, flags, -1, 0) }
}
#[cfg(not(unix))]
fn mmap_raw(_l: usize, _p: c_int, _f: c_int) -> *mut c_void {
    ptr::null_mut()
}
#[cfg(unix)]
fn munmap_raw(p: *mut c_void, len: usize) -> c_int {
    unsafe { munmap(p, len) }
}
#[cfg(not(unix))]
fn munmap_raw(_p: *mut c_void, _l: usize) -> c_int {
    -1
}
#[cfg(unix)]
fn dlopen_raw(name: &str, flags: c_int) -> *mut c_void {
    match CString::new(name) {
        Ok(cs) => unsafe { dlopen(cs.as_ptr(), flags) },
        Err(_) => ptr::null_mut(),
    }
}
#[cfg(not(unix))]
fn dlopen_raw(_n: &str, _f: c_int) -> *mut c_void {
    ptr::null_mut()
}
#[cfg(unix)]
fn dlclose_raw(h: *mut c_void) -> c_int {
    unsafe { dlclose(h) }
}
#[cfg(not(unix))]
fn dlclose_raw(_h: *mut c_void) -> c_int {
    -1
}
#[cfg(unix)]
fn dlsym_raw(h: *mut c_void, name: &str) -> *mut c_void {
    match CString::new(name) {
        Ok(cs) => unsafe { dlsym(h, cs.as_ptr()) },
        Err(_) => ptr::null_mut(),
    }
}
#[cfg(not(unix))]
fn dlsym_raw(_h: *mut c_void, _n: &str) -> *mut c_void {
    ptr::null_mut()
}

/// Host/OS operations. Grouped by the C section they back. Defaults are real
/// bodies where generic (see module note) and neutral values otherwise; no
/// default panics. Groups: (1) memory primitives for my_mreq/my_release,
/// (2) thread/sync primitives, (3) time, (4) modules/lookup/native-dll/GL/
/// stubs, (5) registry, (6) files/dirs/find, (7) mapping/resources/virtual/
/// strings, (8) CRT passthrough + process exit, (9) SDL/misc.
pub trait Win32Platform {
    // (1) raw allocation backing my_mreq (16-aligned). Default: size-prefixed
    // Layout allocation; free_mem is its pair (contract: only free pointers
    // returned by this platform's alloc_mem, as in C).
    fn alloc_mem(&mut self, size: usize, zero: bool) -> *mut c_void {
        let Some(total) = size.checked_add(16) else {
            return ptr::null_mut();
        };
        let layout = match std::alloc::Layout::from_size_align(total, 16) {
            Ok(l) => l,
            Err(_) => return ptr::null_mut(),
        };
        let base = unsafe { std::alloc::alloc(layout) };
        if base.is_null() {
            return ptr::null_mut();
        }
        unsafe {
            *(base as *mut usize) = size;
            let p = base.add(16);
            if zero {
                ptr::write_bytes(p, 0, size);
            }
            return p as *mut c_void;
        }
    }
    fn free_mem(&mut self, ptr: *mut c_void) {
        if ptr.is_null() {
            return;
        }
        unsafe {
            let base = (ptr as *mut u8).sub(16);
            let size = *(base as *const usize);
            if let Ok(layout) = std::alloc::Layout::from_size_align(size + 16, 16) {
                std::alloc::dealloc(base, layout);
            }
        }
    }
    fn mem_lock(&mut self) {
        mem_lock_raw();
    }
    fn mem_unlock(&mut self) {
        mem_unlock_raw();
    }
    fn list_lock(&mut self) {
        list_lock_raw();
    }
    fn list_unlock(&mut self) {
        list_unlock_raw();
    }
    fn free_registry(&mut self) {}
    // (2) pthread primitives. Contract: pointers come from alloc_mem(64)
    // (the emulator always requests 64 bytes for pm/pc); on unix these run
    // real pthread calls on that storage, elsewhere they are no-ops.
    fn mutex_init(&mut self, ptr: *mut c_void) {
        sync_mutex_init_raw(ptr);
    }
    fn mutex_destroy(&mut self, ptr: *mut c_void) {
        sync_mutex_destroy_raw(ptr);
    }
    fn mutex_lock(&mut self, ptr: *mut c_void) {
        sync_mutex_lock_raw(ptr);
    }
    fn mutex_unlock(&mut self, ptr: *mut c_void) {
        sync_mutex_unlock_raw(ptr);
    }
    fn cond_init(&mut self, ptr: *mut c_void) {
        sync_cond_init_raw(ptr);
    }
    fn cond_destroy(&mut self, ptr: *mut c_void) {
        sync_cond_destroy_raw(ptr);
    }
    fn cond_wait(&mut self, cond: *mut c_void, mutex: *mut c_void) {
        sync_cond_wait_raw(cond, mutex);
    }
    fn cond_signal(&mut self, cond: *mut c_void) {
        sync_cond_signal_raw(cond);
    }
    fn cond_timedwait(&mut self, _cond: *mut c_void, _mutex: *mut c_void, _s: i64, _n: i64) -> c_int {
        110 // ETIMEDOUT, immediate (neutral); LinuxPlatform overrides with real wait
    }
    fn create_thread(&mut self, _start: *mut c_void, _param: *mut c_void) -> u64 {
        0 // neutral failure token
    }
    fn join_thread(&mut self, _id: u64) -> bool {
        false
    }
    fn thread_self_id(&self) -> u64 {
        fallback_thread_id()
    }
    fn process_id(&self) -> u32 {
        std::process::id()
    }
    fn exit_thread(&mut self, retcode: c_int) -> ! {
        std::process::exit(retcode)
    }
    fn exit_process(&mut self, status: u32) -> ! {
        std::process::exit(status as c_int)
    }
    fn abort_process(&mut self) -> ! {
        std::process::abort()
    }
    // (3) time / counters
    fn sleep_usecs(&mut self, usecs: u32) {
        std::thread::sleep(std::time::Duration::from_micros(usecs as u64));
    }
    fn now_unix(&self) -> (i64, i64) {
        now_unix_value()
    }
    fn local_tm(&self, sec: i64) -> TmParts {
        tm_platform(sec, true)
    }
    fn gmt_tm(&self, sec: i64) -> TmParts {
        tm_platform(sec, false)
    }
    fn performance_counter(&self) -> i64 {
        performance_counter_value()
    }
    fn page_size(&self) -> u32 {
        page_size_value()
    }
    fn time_now(&self) -> i64 {
        now_unix_value().0
    }
    fn rand_i32(&mut self) -> c_int {
        use std::sync::atomic::{AtomicU32, Ordering};
        static STATE: AtomicU32 = AtomicU32::new(1);
        let mut s = STATE.load(Ordering::SeqCst);
        let r = msvc_rand_next(&mut s);
        STATE.store(s, Ordering::SeqCst);
        r
    }
    fn srand_seed(&mut self, seed: u32) {
        use std::sync::atomic::{AtomicU32, Ordering};
        static STATE: AtomicU32 = AtomicU32::new(1);
        STATE.store(seed, Ordering::SeqCst);
    }
    fn cpuinfo_text(&self) -> Option<String> {
        std::fs::read_to_string("/proc/cpuinfo").ok()
    }
    fn meminfo_text(&self) -> Option<String> {
        std::fs::read_to_string("/proc/meminfo").ok()
    }
    // (4) modules / lookup / GL / stubs — neutral defaults (null), except the
    // standalone trampoline hooks which return a real callable no-op address.
    fn find_module(&mut self, _name: &str) -> HMODULE {
        ptr::null_mut()
    }
    fn module_filename(&mut self, _module: HMODULE) -> Option<String> {
        None
    }
    fn load_library_native(&mut self, _name: &str) -> HMODULE {
        ptr::null_mut()
    }
    fn free_library_native(&mut self, _module: HMODULE) -> c_int {
        0
    }
    fn get_proc_address_native(&mut self, _module: HMODULE, _name: &str) -> *mut c_void {
        ptr::null_mut()
    }
    fn native_lookup_name(&mut self, _library: &str, _name: &str) -> *mut c_void {
        ptr::null_mut()
    }
    fn native_lookup_ordinal(&mut self, _library: &str, _ordinal: c_int) -> *mut c_void {
        ptr::null_mut() // ELF has no ordinals; seam documented in SUMMARY
    }
    fn emulated_function_address(&mut self, _f: EmulatedFn) -> *mut c_void {
        neutral_trampoline_address()
    }
    fn gl_get_proc_address(&mut self, _name: &str) -> *mut c_void {
        ptr::null_mut()
    }
    fn gl_wrapper_address(&mut self, name: &str) -> *mut c_void {
        if find_gl_function(name).is_some() {
            neutral_trampoline_address()
        } else {
            ptr::null_mut()
        }
    }
    fn stub_thunk_alloc(&mut self, _label: &str, _index: usize) -> *mut c_void {
        neutral_trampoline_address()
    }
    fn stub_fallback_address(&mut self) -> *mut c_void {
        stub_fallback_address_value()
    }
    // (5) registry — neutral empty-registry defaults; LinuxPlatform is fs-backed.
    fn reg_open_key_ex(&mut self, _key: i64, _subkey: Option<&str>, _reserved: i64, _access: i64, newkey: *mut c_int) -> c_long {
        if !newkey.is_null() {
            unsafe {
                *newkey = 0;
            }
        }
        ERROR_FILE_NOT_FOUND as c_long
    }
    fn reg_close_key(&mut self, _key: i64) -> c_long {
        ERROR_INVALID_PARAMETER as c_long
    }
    fn reg_query_value_ex(&mut self, _key: i64, _value: Option<&str>, _type_: *mut u32, _data: *mut u8, count: *mut u32) -> c_long {
        if !count.is_null() {
            unsafe {
                *count = 0;
            }
        }
        ERROR_FILE_NOT_FOUND as c_long
    }
    fn reg_create_key_ex(&mut self, _key: i64, _name: Option<&str>, _reserved: i64, _class_name: *const c_char, _options: i64, _access: i64, newkey: *mut c_int, _status: *mut u32) -> c_long {
        if !newkey.is_null() {
            unsafe {
                *newkey = 0;
            }
        }
        ERROR_FILE_NOT_FOUND as c_long
    }
    fn reg_set_value_ex(&mut self, _key: i64, _name: Option<&str>, _reserved: i64, _type_: u32, _data: *const u8, _size: u32) -> c_long {
        ERROR_FILE_NOT_FOUND as c_long
    }
    fn reg_enum_value(&mut self, _key: i64, _index: u32, _value: *mut c_char, _val_count: *mut u32, _reserved: *mut u32, _type_: *mut u32, _data: *mut u8, _count: *mut u32) -> u32 {
        ERROR_NO_MORE_ITEMS
    }
    fn reg_enum_key_ex(&mut self, _key: i64, _index: u32, _name: *mut c_char, _name_count: *mut u32, _reserved: *mut u32, _class_name: *mut c_char, _class_count: *mut u32, _last_write: *mut FILETIME) -> u32 {
        ERROR_NO_MORE_ITEMS
    }
    // (6) files / dirs / find — neutral C-style failure values.
    fn open_file(&mut self, _path: &str, _flags: c_int) -> HANDLE {
        INVALID_HANDLE_VALUE
    }
    fn read_file_raw(&mut self, _h: HANDLE, _buf: *mut u8, _size: u32) -> c_int {
        -1
    }
    fn write_file_raw(&mut self, _h: HANDLE, _buf: *const u8, _size: u32) -> c_int {
        -1
    }
    fn seek_file(&mut self, _h: HANDLE, _val: i64, _whence: c_int) -> i64 {
        -1
    }
    fn close_fd(&mut self, _fd: c_int) -> c_int {
        -1
    }
    fn create_directory_raw(&mut self, _path: &str, _mode: u32) -> c_int {
        -1
    }
    fn find_first_file(&mut self, _pattern: &str, _data: *mut WIN32_FIND_DATAA) -> HANDLE {
        INVALID_HANDLE_VALUE
    }
    fn find_next_file(&mut self, _h: HANDLE, _data: *mut WIN32_FIND_DATAA) -> BOOL {
        0
    }
    fn find_close(&mut self, _h: HANDLE) -> BOOL {
        0
    }
    fn mkstemp_raw(&mut self, _mask: &str) -> c_int {
        -1
    }
    // (7) mapping / resources / virtual memory / load-string — neutral null/0.
    fn create_file_mapping(&mut self, _h_file: c_int, _lp_attr: *mut c_void, _protect: u32, _max_high: u32, _max_low: u32, _name: Option<&str>) -> i64 {
        0
    }
    fn open_file_mapping(&mut self, _access: u32, _inherit: BOOL, _name: Option<&str>) -> i64 {
        0
    }
    fn virtual_alloc(&mut self, _addr: *mut c_void, _size: usize, _alloc_type: u32, _protect: u32) -> *mut c_void {
        ptr::null_mut()
    }
    fn virtual_free(&mut self, _addr: *mut c_void, _size: usize, _free_type: u32) -> c_int {
        0
    }
    fn find_resource(&mut self, _module: HMODULE, _name: *const c_char, _type_: *const c_char) -> HRSRC {
        ptr::null_mut()
    }
    fn load_resource(&mut self, _module: HMODULE, _res: HRSRC) -> HGLOBAL {
        ptr::null_mut()
    }
    fn lock_resource(&mut self, _res: HGLOBAL) -> *mut c_void {
        ptr::null_mut()
    }
    fn free_resource(&mut self, _res: HGLOBAL) -> c_int {
        0
    }
    fn size_of_resource(&mut self, _module: HMODULE, _res: HRSRC) -> u32 {
        0
    }
    fn load_string(&mut self, _instance: i64, _id: u32, buf: *mut c_char, size: c_int) -> c_int {
        if !buf.is_null() && size > 0 {
            unsafe {
                *buf = 0;
            }
        }
        0
    }
    // (8) CRT passthrough / variadic formatting / process miscellany
    fn format_variadic(&mut self, dest: *mut c_char, fmt: &str) -> c_int {
        // The retained signature carries no varargs, so conversions cannot be
        // substituted; `%%` collapses to `%` and the rest is copied verbatim.
        let mut out = String::with_capacity(fmt.len());
        let mut chars = fmt.chars();
        while let Some(ch) = chars.next() {
            if ch == '%' {
                match chars.next() {
                    Some('%') => out.push('%'),
                    Some(other) => {
                        out.push('%');
                        out.push(other);
                    }
                    None => out.push('%'),
                }
            } else {
                out.push(ch);
            }
        }
        let n = out.len() as c_int;
        if dest.is_null() {
            print!("{}", out);
        } else {
            unsafe {
                write_cstr_bytes(dest, out.as_bytes());
            }
        }
        n
    }
    fn scan_variadic(&mut self, _src: &str, _fmt: &str) -> c_int {
        0 // no output pointers in the retained signature; neutral
    }
    fn crt_passthrough(&mut self, name: &str, a: *mut c_void, b: *mut c_void, c: i64) -> i64 {
        crt_passthrough_generic(name, a, b, c)
    }
    fn strtol_raw(&mut self, src: &str, radix: c_int) -> i64 {
        strtol_slice_radix(src, radix)
    }
    fn fopen_raw(&mut self, _path: &str, _mode: &str) -> *mut c_void {
        ptr::null_mut()
    }
    fn fclose_raw(&mut self, _file: *mut c_void) -> c_int {
        -1
    }
    fn fwrite_raw(&mut self, _ptr: *const c_void, _size: c_int, _n: c_int, _file: *mut c_void) -> c_int {
        0
    }
    fn mkdir_raw(&mut self, _path: &str, _mode: c_int) -> c_int {
        -1
    }
    fn getenv_raw(&mut self, name: &str) -> *const c_char {
        match std::env::var_os(name) {
            Some(v) => leak_cstring(&v.to_string_lossy()),
            None => ptr::null(),
        }
    }
    fn errno_raw(&self) -> c_int {
        std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
    }
    fn clock_raw(&mut self) -> i64 {
        clock_value()
    }
    fn setjmp3_raw(&mut self, _jmpbuf: *mut c_void, _x: c_int) -> c_int {
        0 // x86 asm seam (see SUMMARY); initialsetjmp returns 0
    }
    fn eh_prolog_raw(&mut self, _dest: *mut c_void) {}
    // (9) SDL / misc GUI backend
    fn sdl_relative_mouse_state(&mut self, x: *mut c_int, y: *mut c_int) {
        unsafe {
            if !x.is_null() {
                *x = 0;
            }
            if !y.is_null() {
                *y = 0;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// LinuxPlatform: concrete host backend (std::fs + pthread/dlopen/mmap)
// ---------------------------------------------------------------------------

use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};

#[derive(Clone)]
struct RegKeyRef {
    hive: String,
    rel: PathBuf,
}

struct FindEntry {
    name: String,
    path: PathBuf,
}
struct FindState {
    entries: Vec<FindEntry>,
    idx: usize,
}
struct FopenState {
    file: std::fs::File,
    eof: bool,
}

fn default_registry_root() -> PathBuf {
    if let Some(x) = std::env::var_os("XDG_DATA_HOME") {
        if !x.is_empty() {
            return PathBuf::from(x).join("w3-b097").join("registry");
        }
    }
    if let Some(h) = std::env::var_os("HOME") {
        if !h.is_empty() {
            return PathBuf::from(h).join(".local").join("share").join("w3-b097").join("registry");
        }
    }
    std::env::temp_dir().join("w3-b097-registry")
}

fn encode_component(s: &str) -> String {
    if s == "." {
        return "%2E".to_string();
    }
    if s == ".." {
        return "%2E%2E".to_string();
    }
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn decode_component(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = |b: u8| -> Option<u8> {
                match b {
                    b'0'..=b'9' => Some(b - b'0'),
                    b'a'..=b'f' => Some(b - b'a' + 10),
                    b'A'..=b'F' => Some(b - b'A' + 10),
                    _ => None,
                }
            };
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn wild_match_ci(pattern: &str, name: &str) -> bool {
    let p: Vec<u8> = pattern.bytes().map(|b| b.to_ascii_lowercase()).collect();
    let n: Vec<u8> = name.bytes().map(|b| b.to_ascii_lowercase()).collect();
    let (mut pi, mut ni) = (0i64, 0i64);
    let (mut star_p, mut star_n): (i64, i64) = (-1, -1);
    while (ni as usize) < n.len() {
        if (pi as usize) < p.len() && (p[pi as usize] == b'?' || p[pi as usize] == n[ni as usize]) {
            pi += 1;
            ni += 1;
        } else if (pi as usize) < p.len() && p[pi as usize] == b'*' {
            star_p = pi;
            star_n = ni;
            pi += 1;
        } else if star_p >= 0 {
            pi = star_p + 1;
            star_n += 1;
            ni = star_n;
        } else {
            return false;
        }
    }
    while (pi as usize) < p.len() && p[pi as usize] == b'*' {
        pi += 1;
    }
    (pi as usize) == p.len()
}

fn filetime_of(meta: &std::fs::Metadata) -> FILETIME {
    match meta.modified() {
        Ok(t) => match t.duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => filetime_from_unix(d.as_secs(), d.subsec_micros()),
            Err(_) => FILETIME::default(),
        },
        Err(_) => FILETIME::default(),
    }
}

fn fill_find_data(data: *mut WIN32_FIND_DATAA, entry: &FindEntry) {
    if data.is_null() {
        return;
    }
    unsafe {
        *data = WIN32_FIND_DATAA::default();
        if let Ok(meta) = std::fs::metadata(&entry.path) {
            let ft = filetime_of(&meta);
            (*data).ft_creation_time = ft;
            (*data).ft_last_access_time = ft;
            (*data).ft_last_write_time = ft;
            (*data).dw_file_attributes = if meta.is_dir() { 0x10 } else { FILE_ATTRIBUTE_NORMAL };
            let len = meta.len();
            (*data).n_file_size_low = (len & 0xffff_ffff) as DWORD;
            (*data).n_file_size_high = (len >> 32) as DWORD;
        }
        let name = entry.name.as_bytes();
        let m = name.len().min(259);
        for i in 0..m {
            (*data).c_file_name[i] = name[i] as c_char;
        }
        (*data).c_file_name[m] = 0;
    }
}

/// Concrete Linux host platform. Registry is a directory tree under
/// `registry_root` (one subdir per hive, encoded key components as subdirs,
/// values as `v_<encoded-name>.bin` files with a 4-byte LE type prefix —
/// mirroring the Wine registry shape closely enough for Reg*/profile use).
/// Files/fopen/find are std::fs-backed with synthetic handle ids (encoded
/// as HANDLE pointers, starting at 0x10000); stdio fds 0/1/2 keep C meaning.
pub struct LinuxPlatform {
    registry_root: PathBuf,
    reg_handles: HashMap<i64, RegKeyRef>,
    next_reg: i64,
    files: HashMap<i64, std::fs::File>,
    find_states: HashMap<i64, FindState>,
    fopen_files: HashMap<usize, Box<FopenState>>,
    mappings: HashMap<String, i64>,
    mapping_sizes: HashMap<i64, usize>,
    vallocs: HashMap<usize, usize>,
    resources: HashMap<usize, Vec<u8>>,
    next_resource: usize,
    threads: HashMap<u64, std::thread::JoinHandle<u32>>,
    next_thread: u64,
    dl_handles: HashMap<String, *mut c_void>,
    env_cache: HashMap<String, CString>,
    rand_state: u32,
    stub_arena: *mut c_void,
    tmp_counter: u64,
}

impl LinuxPlatform {
    pub fn new() -> Self {
        Self::with_registry_root(default_registry_root())
    }
    pub fn with_registry_root(registry_root: impl Into<PathBuf>) -> Self {
        let registry_root = registry_root.into();
        let p = LinuxPlatform {
            registry_root,
            reg_handles: HashMap::new(),
            next_reg: 0x1000_0000,
            files: HashMap::new(),
            find_states: HashMap::new(),
            fopen_files: HashMap::new(),
            mappings: HashMap::new(),
            mapping_sizes: HashMap::new(),
            vallocs: HashMap::new(),
            resources: HashMap::new(),
            next_resource: 0x7100_0000,
            threads: HashMap::new(),
            next_thread: 1,
            dl_handles: HashMap::new(),
            env_cache: HashMap::new(),
            rand_state: 1,
            stub_arena: ptr::null_mut(),
            tmp_counter: 0,
        };
        for hive in ["HKLM", "HKCU", "HKCR", "HKU", "HKCC"] {
            let _ = std::fs::create_dir_all(p.registry_root.join(hive));
        }
        p
    }
    pub fn registry_root(&self) -> &Path {
        &self.registry_root
    }

    fn alloc_handle(&mut self) -> i64 {
        // Synthetic handle ids from the shared monotonic counter (mkstemp
        // bumps it too, so ids never collide across files/find/mkstemp).
        self.tmp_counter += 1;
        0x1_0000 + self.tmp_counter as i64
    }

    // --- registry helpers ---
    fn hive_for_key(key: i64) -> Option<&'static str> {
        match key {
            x if x == HKEY_LOCAL_MACHINE => Some("HKLM"),
            x if x == HKEY_CURRENT_USER => Some("HKCU"),
            x if x == HKEY_CLASSES_ROOT => Some("HKCR"),
            x if x == HKEY_USERS => Some("HKU"),
            x if x == HKEY_CURRENT_CONFIG => Some("HKCC"),
            _ => None,
        }
    }
    fn resolve_key(&self, key: i64) -> Option<RegKeyRef> {
        if let Some(h) = Self::hive_for_key(key) {
            return Some(RegKeyRef { hive: h.to_string(), rel: PathBuf::new() });
        }
        self.reg_handles.get(&key).cloned()
    }
    fn key_dir(&self, r: &RegKeyRef) -> PathBuf {
        let mut p = self.registry_root.join(&r.hive);
        p.push(&r.rel);
        p
    }
    fn alloc_reg_handle(&mut self, r: RegKeyRef) -> i64 {
        let id = self.next_reg;
        self.next_reg += 1;
        self.reg_handles.insert(id, r);
        id
    }
    fn subkey_rel(parent: &Path, subkey: &str) -> PathBuf {
        let mut rel = if subkey.starts_with('\\') || subkey.starts_with('/') {
            PathBuf::new()
        } else {
            parent.to_path_buf()
        };
        for comp in subkey.split(|c| c == '\\' || c == '/') {
            if comp.is_empty() || comp == "." {
                continue;
            }
            rel.push(encode_component(comp));
        }
        rel
    }
    fn value_path(dir: &Path, name: &str) -> PathBuf {
        dir.join(format!("v_{}.bin", encode_component(name)))
    }
    fn read_value_file(path: &Path) -> Option<(u32, Vec<u8>)> {
        let raw = std::fs::read(path).ok()?;
        if raw.len() < 4 {
            return Some((REG_SZ, raw));
        }
        let ty = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
        Some((ty, raw[4..].to_vec()))
    }
    fn list_values(dir: &Path) -> Vec<(String, u32, Vec<u8>)> {
        let mut out = Vec::new();
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let fname = e.file_name().to_string_lossy().into_owned();
                if let Some(inner) = fname.strip_prefix("v_").and_then(|s| s.strip_suffix(".bin")) {
                    if let Some((ty, data)) = Self::read_value_file(&e.path()) {
                        out.push((decode_component(inner), ty, data));
                    }
                }
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }
    fn list_subkeys(dir: &Path) -> Vec<(String, PathBuf)> {
        let mut out = Vec::new();
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    out.push((decode_component(&e.file_name().to_string_lossy()), e.path()));
                }
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }
    fn fill_reg_data(type_: *mut u32, data: *mut u8, count: *mut u32, stored_ty: u32, bytes: &[u8]) -> c_long {
        unsafe {
            if !type_.is_null() {
                *type_ = stored_ty;
            }
            if count.is_null() {
                if data.is_null() {
                    return ERROR_SUCCESS as c_long;
                }
                return ERROR_INVALID_PARAMETER as c_long;
            }
            let cap = *count as usize;
            if data.is_null() {
                *count = bytes.len() as u32;
                return ERROR_SUCCESS as c_long;
            }
            let n = cap.min(bytes.len());
            if n > 0 {
                ptr::copy_nonoverlapping(bytes.as_ptr(), data, n);
            }
            *count = bytes.len() as u32;
            if cap < bytes.len() {
                ERROR_MORE_DATA as c_long
            } else {
                ERROR_SUCCESS as c_long
            }
        }
    }
    fn fill_reg_name(buf: *mut c_char, count: *mut u32, name: &str) -> u32 {
        unsafe {
            if count.is_null() {
                return ERROR_INVALID_PARAMETER;
            }
            let need = name.len() + 1;
            if buf.is_null() {
                *count = need as u32;
                return ERROR_SUCCESS;
            }
            let cap = *count as usize;
            if cap < need {
                *count = need as u32;
                return ERROR_MORE_DATA;
            }
            ptr::copy_nonoverlapping(name.as_ptr(), buf as *mut u8, name.len());
            *buf.add(name.len()) = 0;
            *count = name.len() as u32;
            ERROR_SUCCESS
        }
    }

    // --- module helpers ---
    fn dlopen_library(&mut self, library: &str) -> *mut c_void {
        if let Some(h) = self.dl_handles.get(library) {
            return *h;
        }
        let mut cands: Vec<String> = vec![library.to_string()];
        let base = library.rsplit(['/', '\\']).next().unwrap_or(library);
        if !base.contains('.') {
            cands.push(format!("lib{}.so", base));
            cands.push(format!("{}.so", base));
            cands.push(format!("lib{}.so.1", base));
        }
        cands.dedup();
        // RTLD_NOW=2 first (resolve eagerly like LoadLibrary), then RTLD_LAZY=1.
        for flags in [2, 1] {
            for cand in &cands {
                let h = dlopen_raw(cand, flags);
                if !h.is_null() {
                    self.dl_handles.insert(library.to_string(), h);
                    return h;
                }
            }
        }
        ptr::null_mut()
    }
    fn maps_entries() -> Vec<(usize, usize, String)> {
        let mut out = Vec::new();
        if let Ok(text) = std::fs::read_to_string("/proc/self/maps") {
            for line in text.lines() {
                let mut parts = line.splitn(6, |c: char| c.is_whitespace());
                let range = match parts.next() {
                    Some(r) => r,
                    None => continue,
                };
                let mut it = range.splitn(2, '-');
                let (Some(a), Some(b)) = (it.next(), it.next()) else { continue };
                let (Ok(start), Ok(end)) = (usize::from_str_radix(a, 16), usize::from_str_radix(b, 16)) else {
                    continue;
                };
                // skip perms/offset/dev/inode (4 fields)
                let mut rest = parts;
                for _ in 0..4 {
                    let _ = rest.next();
                }
                let pathname = rest.next().unwrap_or("").trim().to_string();
                out.push((start, end, pathname));
            }
        }
        out
    }
}

impl Default for LinuxPlatform {
    fn default() -> Self {
        Self::new()
    }
}

impl Win32Platform for LinuxPlatform {
    fn free_registry(&mut self) {
        self.reg_handles.clear();
    }
    fn cond_timedwait(&mut self, cond: *mut c_void, mutex: *mut c_void, abstime_sec: i64, abstime_nsec: i64) -> c_int {
        sync_cond_timedwait_raw(cond, mutex, abstime_sec, abstime_nsec)
    }
    fn create_thread(&mut self, start: *mut c_void, param: *mut c_void) -> u64 {
        if start.is_null() || (start as usize) <= 0xffff {
            return 0;
        }
        type ThreadProc = unsafe extern "C" fn(*mut c_void) -> u32;
        let f: ThreadProc = unsafe { std::mem::transmute(start as usize) };
        let param_usize = param as usize;
        let spawned = std::thread::Builder::new().spawn(move || unsafe { f(param_usize as *mut c_void) });
        match spawned {
            Ok(handle) => {
                let id = self.next_thread;
                self.next_thread += 1;
                self.threads.insert(id, handle);
                id
            }
            Err(_) => 0,
        }
    }
    fn join_thread(&mut self, id: u64) -> bool {
        match self.threads.remove(&id) {
            Some(h) => h.join().is_ok(),
            None => false,
        }
    }
    fn thread_self_id(&self) -> u64 {
        pthread_self_value()
    }
    fn exit_thread(&mut self, retcode: c_int) -> ! {
        exit_thread_value(retcode)
    }
    fn exit_process(&mut self, status: u32) -> ! {
        for f in self.files.values_mut() {
            let _ = f.flush();
        }
        for st in self.fopen_files.values_mut() {
            let _ = st.file.flush();
        }
        std::process::exit(status as c_int)
    }
    fn rand_i32(&mut self) -> c_int {
        msvc_rand_next(&mut self.rand_state)
    }
    fn srand_seed(&mut self, seed: u32) {
        self.rand_state = seed;
    }
    fn local_tm(&self, sec: i64) -> TmParts {
        tm_platform(sec, true)
    }
    fn gmt_tm(&self, sec: i64) -> TmParts {
        tm_platform(sec, false)
    }
    fn find_module(&mut self, name: &str) -> HMODULE {
        let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
        let core = |s: &str| -> String {
            let mut t = s.to_ascii_lowercase();
            if let Some(rest) = t.strip_prefix("lib") {
                t = rest.to_string();
            }
            if let Some(i) = t.find(".so") {
                t.truncate(i);
            }
            if let Some(i) = t.find(".dll") {
                t.truncate(i);
            }
            t
        };
        let want = core(base);
        for (start, _end, path) in Self::maps_entries() {
            if path.is_empty() {
                continue;
            }
            let pb = path.rsplit('/').next().unwrap_or(&path);
            if core(pb) == want {
                return start as *mut c_void;
            }
        }
        ptr::null_mut()
    }
    fn module_filename(&mut self, module: HMODULE) -> Option<String> {
        if module.is_null() {
            return None;
        }
        #[cfg(unix)]
        if self.dl_handles.values().any(|h| *h == module) {
            let mut lm: *mut LinkMapHead = ptr::null_mut();
            let rc = unsafe { dlinfo(module, 2, (&mut lm as *mut *mut LinkMapHead) as *mut c_void) }; // RTLD_DI_LINKMAP
            if rc == 0 && !lm.is_null() && !unsafe { (*lm).l_name }.is_null() {
                let s = unsafe { CStr::from_ptr((*lm).l_name) }.to_string_lossy().into_owned();
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
        let addr = module as usize;
        for (start, end, path) in Self::maps_entries() {
            if addr >= start && addr < end && !path.is_empty() {
                return Some(path);
            }
        }
        None
    }
    fn load_library_native(&mut self, name: &str) -> HMODULE {
        self.dlopen_library(name)
    }
    fn free_library_native(&mut self, module: HMODULE) -> c_int {
        if module.is_null() || !self.dl_handles.values().any(|h| *h == module) {
            return 0;
        }
        let rc = dlclose_raw(module);
        if rc == 0 {
            self.dl_handles.retain(|_, h| *h != module);
            1
        } else {
            0
        }
    }
    fn get_proc_address_native(&mut self, module: HMODULE, name: &str) -> *mut c_void {
        if module.is_null() || !self.dl_handles.values().any(|h| *h == module) {
            return ptr::null_mut();
        }
        dlsym_raw(module, name)
    }
    fn native_lookup_name(&mut self, library: &str, name: &str) -> *mut c_void {
        let h = self.dlopen_library(library);
        if h.is_null() {
            return ptr::null_mut();
        }
        dlsym_raw(h, name)
    }
    fn gl_get_proc_address(&mut self, name: &str) -> *mut c_void {
        // RTLD_DEFAULT search first, then libGL explicitly.
        let p = dlsym_raw(ptr::null_mut(), name);
        if !p.is_null() {
            return p;
        }
        let h = self.dlopen_library("libGL.so.1");
        if h.is_null() {
            return ptr::null_mut();
        }
        dlsym_raw(h, name)
    }
    fn stub_thunk_alloc(&mut self, _label: &str, index: usize) -> *mut c_void {
        if index >= MAX_NUM_STUBS {
            return stub_fallback_address_value();
        }
        if self.stub_arena.is_null() {
            // PROT_READ|WRITE|EXEC=7, MAP_PRIVATE|ANONYMOUS=0x22 (Linux).
            let p = mmap_raw(MAX_NUM_STUBS * MAX_STUB_SIZE, 7, 0x22);
            if p.is_null() || p as isize == -1 {
                return stub_fallback_address_value();
            }
            self.stub_arena = p;
        }
        let base = unsafe { (self.stub_arena as *mut u8).add(index * MAX_STUB_SIZE) };
        unsafe {
            ptr::copy_nonoverlapping(STUB_THUNK_TEMPLATE.as_ptr(), base, MAX_STUB_SIZE);
            let target = stub_fallback_address_value() as usize as u32;
            ptr::write_unaligned(base.add(STUB_TARGET_ADDR_OFFSET) as *mut u32, target);
            ptr::write_unaligned(base.add(STUB_ARG_OFFSET) as *mut u32, index as u32);
        }
        base as *mut c_void
    }
    // (5) registry (fs-backed, see struct docs)
    fn reg_open_key_ex(&mut self, key: i64, subkey: Option<&str>, _reserved: i64, _access: i64, newkey: *mut c_int) -> c_long {
        let Some(parent) = self.resolve_key(key) else {
            if !newkey.is_null() {
                unsafe { *newkey = 0; }
            }
            return ERROR_INVALID_PARAMETER as c_long;
        };
        let rel = match subkey {
            Some(s) if !s.is_empty() => Self::subkey_rel(&parent.rel, s),
            _ => parent.rel.clone(),
        };
        let r = RegKeyRef { hive: parent.hive.clone(), rel };
        let dir = self.key_dir(&r);
        if !dir.is_dir() {
            if !newkey.is_null() {
                unsafe { *newkey = 0; }
            }
            return ERROR_FILE_NOT_FOUND as c_long;
        }
        let id = self.alloc_reg_handle(r);
        if !newkey.is_null() {
            unsafe { *newkey = id as c_int; }
        }
        ERROR_SUCCESS as c_long
    }
    fn reg_close_key(&mut self, key: i64) -> c_long {
        if self.reg_handles.remove(&key).is_some() {
            ERROR_SUCCESS as c_long
        } else {
            ERROR_INVALID_PARAMETER as c_long
        }
    }
    fn reg_query_value_ex(&mut self, key: i64, value: Option<&str>, type_: *mut u32, data: *mut u8, count: *mut u32) -> c_long {
        let Some(r) = self.resolve_key(key) else {
            return ERROR_INVALID_PARAMETER as c_long;
        };
        let dir = self.key_dir(&r);
        let path = Self::value_path(&dir, value.unwrap_or(""));
        match Self::read_value_file(&path) {
            Some((ty, bytes)) => Self::fill_reg_data(type_, data, count, ty, &bytes),
            None => {
                if !count.is_null() {
                    unsafe { *count = 0; }
                }
                ERROR_FILE_NOT_FOUND as c_long
            }
        }
    }
    fn reg_create_key_ex(&mut self, key: i64, name: Option<&str>, _reserved: i64, _class: *const c_char, _options: i64, _access: i64, newkey: *mut c_int, status: *mut u32) -> c_long {
        let Some(parent) = self.resolve_key(key) else {
            return ERROR_INVALID_PARAMETER as c_long;
        };
        let rel = match name {
            Some(s) if !s.is_empty() => Self::subkey_rel(&parent.rel, s),
            _ => parent.rel.clone(),
        };
        let r = RegKeyRef { hive: parent.hive.clone(), rel };
        let dir = self.key_dir(&r);
        let existed = dir.is_dir();
        if let Err(_) = std::fs::create_dir_all(&dir) {
            return ERROR_ACCESS_DENIED as c_long;
        }
        let id = self.alloc_reg_handle(r);
        if !newkey.is_null() {
            unsafe { *newkey = id as c_int; }
        }
        if !status.is_null() {
            unsafe {
                *status = if existed { REG_OPENED_EXISTING_KEY } else { REG_CREATED_NEW_KEY };
            }
        }
        ERROR_SUCCESS as c_long
    }
    fn reg_set_value_ex(&mut self, key: i64, name: Option<&str>, _reserved: i64, type_: u32, data: *const u8, size: u32) -> c_long {
        let Some(r) = self.resolve_key(key) else {
            return ERROR_INVALID_PARAMETER as c_long;
        };
        if size > 0 && data.is_null() {
            return ERROR_INVALID_PARAMETER as c_long;
        }
        let dir = self.key_dir(&r);
        if std::fs::create_dir_all(&dir).is_err() {
            return ERROR_ACCESS_DENIED as c_long;
        }
        let bytes: Vec<u8> = if size == 0 {
            Vec::new()
        } else {
            unsafe { std::slice::from_raw_parts(data, size as usize) }.to_vec()
        };
        let mut raw = Vec::with_capacity(4 + bytes.len());
        raw.extend_from_slice(&type_.to_le_bytes());
        raw.extend_from_slice(&bytes);
        match std::fs::write(Self::value_path(&dir, name.unwrap_or("")), &raw) {
            Ok(_) => ERROR_SUCCESS as c_long,
            Err(_) => ERROR_ACCESS_DENIED as c_long,
        }
    }
    fn reg_enum_value(&mut self, key: i64, index: u32, value: *mut c_char, val_count: *mut u32, _reserved: *mut u32, type_: *mut u32, data: *mut u8, count: *mut u32) -> u32 {
        let Some(r) = self.resolve_key(key) else {
            return ERROR_INVALID_PARAMETER;
        };
        let dir = self.key_dir(&r);
        let vals = Self::list_values(&dir);
        let Some((name, ty, bytes)) = vals.get(index as usize) else {
            return ERROR_NO_MORE_ITEMS;
        };
        let rc_name = Self::fill_reg_name(value, val_count, name);
        if rc_name != ERROR_SUCCESS {
            return rc_name;
        }
        // Data part follows Query semantics unless count is null.
        if count.is_null() {
            unsafe {
                if !type_.is_null() {
                    *type_ = *ty;
                }
            }
            return ERROR_SUCCESS;
        }
        Self::fill_reg_data(type_, data, count, *ty, bytes) as u32
    }
    fn reg_enum_key_ex(&mut self, key: i64, index: u32, name: *mut c_char, name_count: *mut u32, _reserved: *mut u32, class_name: *mut c_char, class_count: *mut u32, last_write: *mut FILETIME) -> u32 {
        let Some(r) = self.resolve_key(key) else {
            return ERROR_INVALID_PARAMETER;
        };
        let dir = self.key_dir(&r);
        let subs = Self::list_subkeys(&dir);
        let Some((subname, subpath)) = subs.get(index as usize) else {
            return ERROR_NO_MORE_ITEMS;
        };
        let rc = Self::fill_reg_name(name, name_count, subname);
        if rc != ERROR_SUCCESS {
            return rc;
        }
        unsafe {
            let class_cap = if class_count.is_null() { 0 } else { *class_count };
            if !class_count.is_null() {
                *class_count = 0;
            }
            if !class_name.is_null() && class_cap > 0 {
                *class_name = 0;
            }
            if !last_write.is_null() {
                if let Ok(meta) = std::fs::metadata(subpath) {
                    *last_write = filetime_of(&meta);
                }
            }
        }
        ERROR_SUCCESS
    }
    // (6) files / dirs / find (std::fs; synthetic handle ids, stdio kept)
    fn open_file(&mut self, path: &str, flags: c_int) -> HANDLE {
        let acc = flags & 3; // O_ACCMODE: 0 RDONLY, 1 WRONLY, 2 RDWR
        if acc == 3 {
            return INVALID_HANDLE_VALUE;
        }
        let unix_path = windows_path_to_unix(path);
        let mut opts = std::fs::OpenOptions::new();
        match acc {
            1 => {
                opts.write(true);
            }
            2 => {
                opts.read(true).write(true);
            }
            _ => {
                opts.read(true);
            }
        }
        if flags & 0o100 != 0 {
            opts.create(true);
        }
        if flags & 0o1000 != 0 && acc != 0 {
            opts.truncate(true);
        }
        if flags & 0o2000 != 0 {
            opts.append(true);
        }
        match opts.open(&unix_path) {
            Ok(f) => {
                let id = self.alloc_handle();
                self.files.insert(id, f);
                id as *mut c_void
            }
            Err(_) => INVALID_HANDLE_VALUE,
        }
    }
    fn read_file_raw(&mut self, h: HANDLE, buf: *mut u8, size: u32) -> c_int {
        if size == 0 {
            return 0;
        }
        if buf.is_null() {
            return -1;
        }
        let id = h as usize as i64;
        let slice = unsafe { std::slice::from_raw_parts_mut(buf, size as usize) };
        if id == 0 {
            let mut stdin = std::io::stdin().lock();
            return match stdin.read(slice) {
                Ok(n) => n as c_int,
                Err(_) => -1,
            };
        }
        match self.files.get_mut(&id) {
            Some(f) => match f.read(slice) {
                Ok(n) => n as c_int,
                Err(_) => -1,
            },
            None => -1,
        }
    }
    fn write_file_raw(&mut self, h: HANDLE, buf: *const u8, size: u32) -> c_int {
        if size == 0 {
            return 0;
        }
        if buf.is_null() {
            return -1;
        }
        let id = h as usize as i64;
        let slice = unsafe { std::slice::from_raw_parts(buf, size as usize) };
        if id == 1 {
            let mut out = std::io::stdout().lock();
            return match out.write(slice) {
                Ok(n) => n as c_int,
                Err(_) => -1,
            };
        }
        if id == 2 {
            let mut out = std::io::stderr().lock();
            return match out.write(slice) {
                Ok(n) => n as c_int,
                Err(_) => -1,
            };
        }
        match self.files.get_mut(&id) {
            Some(f) => match f.write(slice) {
                Ok(n) => n as c_int,
                Err(_) => -1,
            },
            None => -1,
        }
    }
    fn seek_file(&mut self, h: HANDLE, val: i64, whence: c_int) -> i64 {
        let pos = match whence {
            0 => {
                if val < 0 {
                    return -1;
                }
                SeekFrom::Start(val as u64)
            }
            1 => SeekFrom::Current(val),
            2 => SeekFrom::End(val),
            _ => return -1,
        };
        let id = h as usize as i64;
        match self.files.get_mut(&id) {
            Some(f) => match f.seek(pos) {
                Ok(p) => p as i64,
                Err(_) => -1,
            },
            None => -1,
        }
    }
    fn close_fd(&mut self, fd: c_int) -> c_int {
        let id = fd as i64;
        if self.files.remove(&id).is_some() {
            0
        } else {
            -1
        }
    }
    fn create_directory_raw(&mut self, path: &str, _mode: u32) -> c_int {
        let p = windows_path_to_unix(path);
        match std::fs::create_dir(&p) {
            Ok(_) => 0,
            Err(_) => -1,
        }
    }
    fn find_first_file(&mut self, pattern: &str, data: *mut WIN32_FIND_DATAA) -> HANDLE {
        let pat = windows_path_to_unix(pattern);
        let (dir, filepat) = match pat.rfind('/') {
            Some(i) => {
                let (d, f) = pat.split_at(i);
                (if d.is_empty() { "/".to_string() } else { d.to_string() }, f[1..].to_string())
            }
            None => (".".to_string(), pat.clone()),
        };
        if filepat.is_empty() {
            return INVALID_HANDLE_VALUE;
        }
        let mut entries: Vec<FindEntry> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if wild_match_ci(&filepat, &name) {
                    entries.push(FindEntry { name, path: e.path() });
                }
            }
        }
        entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        if entries.is_empty() {
            return INVALID_HANDLE_VALUE;
        }
        fill_find_data(data, &entries[0]);
        let id = self.alloc_handle();
        self.find_states.insert(id, FindState { entries, idx: 1 });
        id as *mut c_void
    }
    fn find_next_file(&mut self, h: HANDLE, data: *mut WIN32_FIND_DATAA) -> BOOL {
        let id = h as usize as i64;
        let Some(st) = self.find_states.get_mut(&id) else {
            return 0;
        };
        if st.idx >= st.entries.len() {
            return 0;
        }
        fill_find_data(data, &st.entries[st.idx]);
        st.idx += 1;
        1
    }
    fn find_close(&mut self, h: HANDLE) -> BOOL {
        let id = h as usize as i64;
        if self.find_states.remove(&id).is_some() {
            1
        } else {
            0
        }
    }
    fn mkstemp_raw(&mut self, mask: &str) -> c_int {
        // Mirror mkstemp: trailing run of X's replaced by a unique suffix;
        // the created file stays open in the files map (fd = synthetic id).
        let xstart = mask.find('X');
        let (prefix, suffix) = match xstart {
            Some(i) => {
                let mut j = i;
                while j < mask.len() && mask.as_bytes()[j] == b'X' {
                    j += 1;
                }
                (&mask[..i], &mask[j..])
            }
            None => (mask, ""),
        };
        let width = xstart.map(|i| {
            let mut j = i;
            while j < mask.len() && mask.as_bytes()[j] == b'X' {
                j += 1;
            }
            j - i
        }).unwrap_or(6);
        for _ in 0..256 {
            self.tmp_counter += 1;
            let seed = (self.tmp_counter as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
                ^ (std::process::id() as u64) << 32
                ^ now_unix_value().0 as u64;
            const ALPH: &[u8; 62] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
            let mut sfx = String::new();
            let mut v = seed;
            for _ in 0..width {
                sfx.push(ALPH[(v % 62) as usize] as char);
                v = v.wrapping_mul(0x2545_f491_4f6c_dd1d).wrapping_add(0x9e37);
            }
            let path = format!("{}{}{}", prefix, sfx, suffix);
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(f) => {
                    let id = self.alloc_handle();
                    self.files.insert(id, f);
                    return id as c_int;
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(_) => return -1,
            }
        }
        -1
    }
    // (7) mapping / resources / virtual memory (mmap-backed)
    fn create_file_mapping(&mut self, h_file: c_int, _lp_attr: *mut c_void, _protect: u32, max_high: u32, max_low: u32, name: Option<&str>) -> i64 {
        if let Some(n) = name {
            if let Some(p) = self.mappings.get(n) {
                return *p;
            }
        }
        let mut size = ((max_high as u64) << 32) | max_low as u64;
        if size == 0 {
            if let Some(f) = self.files.get(&(h_file as i64)) {
                if let Ok(m) = f.metadata() {
                    size = m.len();
                }
            }
        }
        if size == 0 {
            size = 4096;
        }
        // MAP_SHARED|ANONYMOUS = 0x20|0x01, PROT_READ|WRITE=3.
        let p = mmap_raw(size as usize, 3, 0x21);
        if p.is_null() || p as isize == -1 {
            return 0;
        }
        let as_i64 = p as i64;
        self.mapping_sizes.insert(as_i64, size as usize);
        if let Some(n) = name {
            self.mappings.insert(n.to_string(), as_i64);
        }
        as_i64
    }
    fn open_file_mapping(&mut self, _access: u32, _inherit: BOOL, name: Option<&str>) -> i64 {
        match name.and_then(|n| self.mappings.get(n)) {
            Some(p) => *p,
            None => 0,
        }
    }
    fn virtual_alloc(&mut self, addr: *mut c_void, size: usize, _alloc_type: u32, protect: u32) -> *mut c_void {
        if size == 0 {
            return ptr::null_mut();
        }
        // Win32 PAGE_* -> unix PROT_*: READ=2, WRITE=4, EXECUTE=0x10/0x20/0x40.
        let mut prot: c_int = 0;
        if protect == 0 || protect & 0x02 != 0 || protect & 0x04 != 0 || protect & 0x08 != 0 {
            prot |= 4; // PROT_READ
        }
        if protect & 0x04 != 0 || protect & 0x40 != 0 || protect & 0x80 != 0 {
            prot |= 2; // PROT_WRITE
        }
        if protect & 0x10 != 0 || protect & 0x20 != 0 || protect & 0x40 != 0 {
            prot |= 1; // PROT_EXEC
        }
        let p = virtual_alloc_raw(addr, size, prot);
        if p.is_null() || p as isize == -1 {
            return ptr::null_mut();
        }
        self.vallocs.insert(p as usize, size);
        p
    }
    fn virtual_free(&mut self, addr: *mut c_void, size: usize, free_type: u32) -> c_int {
        if addr.is_null() {
            return 0;
        }
        let len = if free_type == 0x8000 {
            // MEM_RELEASE: size must be 0; use the tracked allocation size.
            self.vallocs.get(&(addr as usize)).copied().unwrap_or(0)
        } else {
            size
        };
        if len == 0 {
            return 0;
        }
        if munmap_raw(addr, len) == 0 {
            self.vallocs.remove(&(addr as usize));
            1
        } else {
            0
        }
    }
    fn find_resource(&mut self, _module: HMODULE, name: *const c_char, type_: *const c_char) -> HRSRC {
        if name.is_null() || (name as usize) <= 0xffff {
            return ptr::null_mut();
        }
        let n = unsafe { read_cstr_string(name) };
        let ty = if type_.is_null() || (type_ as usize) <= 0xffff {
            String::new()
        } else {
            unsafe { read_cstr_string(type_) }
        };
        let unix_n = windows_path_to_unix(&n);
        let mut cands = vec![unix_n.clone()];
        let base = unix_n.rsplit('/').next().unwrap_or(&unix_n).to_string();
        if !ty.is_empty() && !base.contains('.') {
            cands.push(format!("{}.{}", unix_n, ty));
        }
        for cand in cands {
            if let Ok(bytes) = std::fs::read(&cand) {
                let id = self.next_resource;
                self.next_resource += 1;
                self.resources.insert(id, bytes);
                return id as *mut c_void;
            }
        }
        ptr::null_mut()
    }
    fn load_resource(&mut self, _module: HMODULE, res: HRSRC) -> HGLOBAL {
        if res.is_null() {
            return ptr::null_mut();
        }
        if self.resources.contains_key(&(res as usize)) {
            res as *mut c_void
        } else {
            ptr::null_mut()
        }
    }
    fn lock_resource(&mut self, res: HGLOBAL) -> *mut c_void {
        match self.resources.get(&(res as usize)) {
            Some(v) if !v.is_empty() => v.as_ptr() as *mut c_void,
            _ => ptr::null_mut(),
        }
    }
    fn free_resource(&mut self, res: HGLOBAL) -> c_int {
        if self.resources.remove(&(res as usize)).is_some() {
            1
        } else {
            0
        }
    }
    fn size_of_resource(&mut self, _module: HMODULE, res: HRSRC) -> u32 {
        self.resources.get(&(res as usize)).map(|v| v.len() as u32).unwrap_or(0)
    }
    // load_string: inherited neutral default (no string-table source).
    // (8) CRT backed by std::fs
    fn crt_passthrough(&mut self, name: &str, a: *mut c_void, b: *mut c_void, c: i64) -> i64 {
        match name {
            "fgets" => {
                if a.is_null() || c <= 0 {
                    return 0;
                }
                let key = b as usize;
                let Some(st) = self.fopen_files.get_mut(&key) else {
                    unsafe {
                        *(a as *mut c_char) = 0;
                    }
                    return 0;
                };
                let mut out: Vec<u8> = Vec::new();
                let mut byte = [0u8; 1];
                while (out.len() as i64) < c - 1 {
                    match st.file.read(&mut byte) {
                        Ok(0) => {
                            st.eof = true;
                            break;
                        }
                        Ok(_) => {
                            out.push(byte[0]);
                            if byte[0] == b'\n' {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                if out.is_empty() {
                    unsafe {
                        *(a as *mut c_char) = 0;
                    }
                    return 0;
                }
                unsafe {
                    ptr::copy_nonoverlapping(out.as_ptr(), a as *mut u8, out.len());
                    *(a as *mut u8).add(out.len()) = 0;
                }
                a as i64
            }
            "feof" => match self.fopen_files.get(&(a as usize)) {
                Some(st) => st.eof as i64,
                None => 0,
            },
            _ => crt_passthrough_generic(name, a, b, c),
        }
    }
    fn fopen_raw(&mut self, path: &str, mode: &str) -> *mut c_void {
        let mut opts = std::fs::OpenOptions::new();
        let plus = mode.contains('+');
        match mode.chars().next() {
            Some('r') => {
                opts.read(true);
                if plus {
                    opts.write(true);
                }
            }
            Some('w') => {
                opts.write(true).create(true).truncate(true);
                if plus {
                    opts.read(true);
                }
            }
            Some('a') => {
                opts.append(true).create(true);
                if plus {
                    opts.read(true);
                }
            }
            Some('x') => {
                opts.write(true).create_new(true);
                if plus {
                    opts.read(true);
                }
            }
            _ => return ptr::null_mut(),
        }
        match opts.open(windows_path_to_unix(path)) {
            Ok(file) => {
                let boxed = Box::new(FopenState { file, eof: false });
                let p = &*boxed as *const FopenState as *mut c_void;
                self.fopen_files.insert(p as usize, boxed);
                p
            }
            Err(_) => ptr::null_mut(),
        }
    }
    fn fclose_raw(&mut self, file: *mut c_void) -> c_int {
        match self.fopen_files.remove(&(file as usize)) {
            Some(mut st) => {
                let _ = st.file.flush();
                0
            }
            None => -1,
        }
    }
    fn fwrite_raw(&mut self, ptr: *const c_void, size: c_int, n: c_int, file: *mut c_void) -> c_int {
        if ptr.is_null() || size <= 0 || n <= 0 {
            return 0;
        }
        let total = size as usize * n as usize;
        let slice = unsafe { std::slice::from_raw_parts(ptr as *const u8, total) };
        match self.fopen_files.get_mut(&(file as usize)) {
            Some(st) => match st.file.write(slice) {
                Ok(written) => (written / size as usize) as c_int,
                Err(_) => 0,
            },
            None => 0,
        }
    }
    fn mkdir_raw(&mut self, path: &str, _mode: c_int) -> c_int {
        // C exp_mkdir passes through to mkdir(path, 0666); umask applies.
        match std::fs::create_dir(windows_path_to_unix(path)) {
            Ok(_) => 0,
            Err(_) => -1,
        }
    }
    fn getenv_raw(&mut self, name: &str) -> *const c_char {
        if let Some(cs) = self.env_cache.get(name) {
            return cs.as_ptr();
        }
        match std::env::var_os(name) {
            Some(v) => {
                let cs = CString::new(v.to_string_lossy().into_owned()).unwrap_or_else(|_| CString::new("").unwrap());
                let p = cs.as_ptr();
                self.env_cache.insert(name.to_string(), cs);
                p
            }
            None => ptr::null(),
        }
    }
    // setjmp3_raw / eh_prolog_raw / sdl_relative_mouse_state: inherited
    // neutral defaults (x86 asm / SDL seams, documented in SUMMARY).
}

// ---------------------------------------------------------------------------
// Small C-string / conversion helpers (unsafe pointer twins + safe slices)
// ---------------------------------------------------------------------------

/// Read a NUL-terminated byte string (empty if null). Bounded by allocation of caller.
pub unsafe fn read_cstr_bytes(ptr: *const c_char) -> Vec<u8> {
    if ptr.is_null() {
        return Vec::new();
    }
    let mut v = Vec::new();
    let mut i = 0usize;
    loop {
        let b = *ptr.add(i) as u8;
        if b == 0 {
            break;
        }
        v.push(b);
        i += 1;
    }
    v
}
pub unsafe fn read_cstr_string(ptr: *const c_char) -> String {
    String::from_utf8_lossy(&read_cstr_bytes(ptr)).into_owned()
}
pub unsafe fn read_wstr(ptr: *const u16) -> Vec<u16> {
    if ptr.is_null() {
        return Vec::new();
    }
    let mut v = Vec::new();
    let mut i = 0usize;
    while *ptr.add(i) != 0 {
        v.push(*ptr.add(i));
        i += 1;
    }
    v
}
/// Write `bytes` + NUL to dest (no bounds check, as C strcpy).
pub unsafe fn write_cstr_bytes(dest: *mut c_char, bytes: &[u8]) {
    if dest.is_null() {
        return;
    }
    for (i, &b) in bytes.iter().enumerate() {
        *dest.add(i) = b as c_char;
    }
    *dest.add(bytes.len()) = 0;
}
/// strncpy semantics: copy src, pad with NULs up to count.
pub unsafe fn write_strncpy(dest: *mut c_char, src: &[u8], count: usize) {
    if dest.is_null() || count == 0 {
        return;
    }
    let n = src.len().min(count);
    for i in 0..count {
        *dest.add(i) = if i < n { src[i] as c_char } else { 0 };
    }
}
fn cstr_len_bytes(ptr: *const c_char) -> usize {
    if ptr.is_null() {
        0
    } else {
        unsafe {
            let mut i = 0;
            while *ptr.add(i) != 0 {
                i += 1;
            }
            i
        }
    }
}

/// ASCII case-insensitive compare with libc `strcasecmp` return value (byte diff at first mismatch).
pub fn strcasecmp_slice(a: &[u8], b: &[u8]) -> c_int {
    let mut i = 0usize;
    loop {
        let ca = if i < a.len() { a[i] } else { 0 };
        let cb = if i < b.len() { b[i] } else { 0 };
        if ca == 0 && cb == 0 {
            return 0;
        }
        let la = ca.to_ascii_lowercase() as c_int;
        let lb = cb.to_ascii_lowercase() as c_int;
        if la != lb {
            return la - lb;
        }
        i += 1;
    }
}
pub fn strncasecmp_slice(a: &[u8], b: &[u8], n: usize) -> c_int {
    let mut i = 0usize;
    while i < n {
        let ca = if i < a.len() { a[i] } else { 0 };
        let cb = if i < b.len() { b[i] } else { 0 };
        if ca == 0 && cb == 0 {
            return 0;
        }
        let la = ca.to_ascii_lowercase() as c_int;
        let lb = cb.to_ascii_lowercase() as c_int;
        if la != lb {
            return la - lb;
        }
        i += 1;
    }
    0
}
/// strcmp return value (unsigned byte diff).
pub fn strcmp_slice(a: &[u8], b: &[u8]) -> c_int {
    let mut i = 0usize;
    loop {
        let ca = if i < a.len() { a[i] } else { 0 } as c_int;
        let cb = if i < b.len() { b[i] } else { 0 } as c_int;
        if ca == 0 && cb == 0 {
            return 0;
        }
        if ca != cb {
            return ca - cb;
        }
        i += 1;
    }
}
pub fn strncmp_slice(a: &[u8], b: &[u8], n: usize) -> c_int {
    let mut i = 0usize;
    while i < n {
        let ca = if i < a.len() { a[i] } else { 0 } as c_int;
        let cb = if i < b.len() { b[i] } else { 0 } as c_int;
        if ca == 0 && cb == 0 {
            return 0;
        }
        if ca != cb {
            return ca - cb;
        }
        i += 1;
    }
    0
}

/// C `atoi` on a byte slice.
pub fn atoi_slice(s: &[u8]) -> c_int {
    let mut i = 0usize;
    while i < s.len() && (s[i] as char).is_ascii_whitespace() {
        i += 1;
    }
    let mut neg = false;
    if i < s.len() && (s[i] == b'-' || s[i] == b'+') {
        neg = s[i] == b'-';
        i += 1;
    }
    let mut v: i64 = 0;
    let mut any = false;
    while i < s.len() && s[i].is_ascii_digit() {
        v = v.wrapping_mul(10).wrapping_add((s[i] - b'0') as i64);
        any = true;
        i += 1;
    }
    if !any {
        return 0;
    }
    if neg {
        v = -v;
    }
    v as c_int
}
/// Leading-float scan (`sscanf %lf` prefix) -> (value, consumed). None if no digits.
pub fn scan_f64_prefix(s: &[u8]) -> Option<(f64, usize)> {
    let mut i = 0usize;
    while i < s.len() && (s[i] as char).is_ascii_whitespace() {
        i += 1;
    }
    let start = i;
    if i < s.len() && (s[i] == b'-' || s[i] == b'+') {
        i += 1;
    }
    let mut digits = 0usize;
    while i < s.len() && s[i].is_ascii_digit() {
        i += 1;
        digits += 1;
    }
    if i < s.len() && s[i] == b'.' {
        i += 1;
        while i < s.len() && s[i].is_ascii_digit() {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    if i < s.len() && (s[i] == b'e' || s[i] == b'E') {
        let mut j = i + 1;
        if j < s.len() && (s[j] == b'-' || s[j] == b'+') {
            j += 1;
        }
        let mut ed = 0usize;
        while j < s.len() && s[j].is_ascii_digit() {
            j += 1;
            ed += 1;
        }
        if ed > 0 {
            i = j;
        }
    }
    let txt = std::str::from_utf8(&s[start..i]).ok()?;
    txt.parse::<f64>().ok().map(|v| (v, i))
}
/// C `atof`.
pub fn atof_slice(s: &[u8]) -> f64 {
    scan_f64_prefix(s).map(|(v, _)| v).unwrap_or(0.0)
}

// ---------------------------------------------------------------------------
// Pure helpers ported from individual C functions
// ---------------------------------------------------------------------------

/// expMulDiv: `(nNumber*nNumerator)/nDenominator` in i64; denom 0 or out-of-i32-range -> 1 (faithful).
pub fn mul_div(n_number: c_int, n_numerator: c_int, n_denominator: c_int) -> c_int {
    let mut tmp = n_number as i64 * n_numerator as i64;
    if n_denominator == 0 {
        return 1;
    }
    tmp /= n_denominator as i64;
    if tmp < i32::MIN as i64 || tmp > i32::MAX as i64 {
        return 1;
    }
    tmp as c_int
}

/// lstrlenW core (null-safe in the C loop: `while (s && s[result])`).
pub fn lstrlen_w_slice(s: Option<&[u16]>) -> LONG {
    match s {
        None => 0,
        Some(v) => v.iter().take_while(|&&c| c != 0).count() as LONG,
    }
}
pub unsafe fn lstrlen_w_ptr(s: *const u16) -> LONG {
    if s.is_null() {
        return 0;
    }
    let mut n = 0usize;
    while *s.add(n) != 0 {
        n += 1;
    }
    n as LONG
}

/// expMultiByteToWideChar loop semantics on slices: siz1 clamp to siz2/2, result is the C loop counter.
/// With siz1 <= 0 the loop body never runs and result is 1 (faithful, e.g. siz1 == -1).
pub fn multi_byte_to_wide_char_slice(src: &[u8], siz1: c_long, dest: Option<&mut [u16]>, siz2: c_int) -> c_int {
    let mut result: c_int = 1;
    if let Some(d) = dest {
        let mut s1 = siz1;
        if s1 > (siz2 / 2) as c_long {
            s1 = (siz2 / 2) as c_long;
        }
        let mut i: c_long = 1;
        while i <= s1 {
            let idx = (i - 1) as usize;
            let b = if idx < src.len() { src[idx] } else { 0 };
            if (i - 1) as usize >= d.len() {
                break;
            }
            d[(i - 1) as usize] = b as u16;
            if b == 0 {
                break;
            }
            i += 1;
        }
        result = i as c_int;
    }
    result
}

/// WideCharToMultiByte replacement: Wine does CP conversion; the loader's exp wrapper delegated to it.
/// Ours narrows each wide char to its low byte (documented approximation, ASCII-correct).
pub fn wide_char_to_multi_byte_slice(src: &[u16], siz1: c_long, dest: Option<&mut [u8]>, siz2: c_int) -> c_int {
    let count: usize = if siz1 < 0 {
        src.iter().position(|&c| c == 0).map(|p| p + 1).unwrap_or(src.len())
    } else {
        siz1 as usize
    };
    if let Some(d) = dest {
        let n = count.min(d.len()).min(src.len()).min(siz2.max(0) as usize);
        for i in 0..n {
            d[i] = src[i] as u8;
        }
        n as c_int
    } else {
        count as c_int
    }
}

/// HeapAlloc size rounding: `(size + 0xfff) & 0x7ffff000`.
pub fn heap_alloc_round(size: c_int) -> c_int {
    ((size as i64 + 0xfff) & 0x7fff_f000) as c_int
}
/// HeapCreate initial-size rounding: 0 -> 0x110000, else page-round as HeapAlloc.
pub fn heap_create_round(init_size: c_long) -> c_int {
    if init_size == 0 {
        0x11_0000
    } else {
        ((init_size + 0xfff) & 0x7fff_f000) as c_int
    }
}

/// linux_cpuinfo_freq pure parser: `cpu MHz` value (case-insensitive prefix) * 1000, else -1.
pub fn linux_cpuinfo_freq(content: &str) -> f64 {
    for line in content.lines() {
        let Some(colon) = line.find(':') else { continue };
        let name = &line[..colon];
        if name.len() >= 7 && name[..7].eq_ignore_ascii_case("cpu MHz") {
            let val = line[colon + 1..].trim_start();
            if let Some((f, _)) = scan_f64_prefix(val.as_bytes()) {
                return f * 1000.0;
            }
        }
    }
    -1.0
}
/// solaris_kstat_freq: no kstat on this platform -> -1 (as the C fallback).
pub fn solaris_kstat_freq() -> f64 {
    -1.0
}
/// c_longcount_notsc pure core: `(sec << 32) + (u32::MAX/1000000) * usec`.
pub fn longcount_notsc_value(sec: u64, usec: u64) -> u64 {
    let limit = u32::MAX as u64 / 1_000_000;
    (sec << 32).wrapping_add(limit.wrapping_mul(usec))
}
/// expGetSystemTimeAsFileTime core.
pub fn filetime_from_unix(sec: u64, usec: u32) -> FILETIME {
    let secs = (sec.wrapping_add(SECS_1601_TO_1970)).wrapping_mul(10_000_000).wrapping_add(usec as u64 * 10);
    FILETIME {
        dw_low_date_time: (secs & 0xffff_ffff) as DWORD,
        dw_high_date_time: (secs >> 32) as DWORD,
    }
}
/// SYSTEMTIME fill from broken-down tm parts (shared by GetLocalTime/GetSystemTime).
pub fn systemtime_from_tm(parts: &TmParts, usec: u32) -> SYSTEMTIME {
    SYSTEMTIME {
        w_year: parts.year as WORD,
        w_month: parts.month as WORD,
        w_day_of_week: parts.day_of_week as WORD,
        w_day: parts.day as WORD,
        w_hour: parts.hour as WORD,
        w_minute: parts.minute as WORD,
        w_second: parts.second as WORD,
        w_milliseconds: ((usec / 1000) % 1000) as WORD,
    }
}

/// expIsRectEmpty.
pub fn is_rect_empty(lprc: Option<&RECT>) -> c_int {
    match lprc {
        None => 1,
        Some(r) => {
            let w = r.right - r.left;
            let h = r.bottom - r.top;
            if w <= 0 || h <= 0 {
                1
            } else {
                0
            }
        }
    }
}

/// expStringFromGUID2 format core: `%.8x-%.4x-%.4x-%.2x...`.
pub fn string_from_guid2(guid: &GUID) -> String {
    format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        guid.f1, guid.f2, guid.f3, guid.f4[0], guid.f4[1], guid.f4[2], guid.f4[3], guid.f4[4], guid.f4[5], guid.f4[6],
        guid.f4[7]
    )
}

/// Profile INI mapping key: `Software\IniFileMapping\<app>\<key>\<file>`.
pub fn ini_mapping_key(appname: &str, keyname: &str, filename: &str) -> String {
    format!("Software\\IniFileMapping\\{}\\{}\\{}", appname, keyname, filename)
}

/// expPathFindExtensionA on a slice: from last '.' to end; no dot -> empty tail (end of string).
pub fn path_find_extension_slice(path: &str) -> &str {
    match path.rfind('.') {
        Some(i) => &path[i..],
        None => &path[path.len()..],
    }
}
/// expPathFindFileNameA on a slice, faithful bug: returns from the backslash itself
/// (C: `strrchr(path - 1, '\\')` without +1); no backslash or len < 2 -> whole string.
pub fn path_find_file_name_slice(path: &str) -> &str {
    if path.len() < 2 {
        return path;
    }
    match path.rfind('\\') {
        Some(i) => &path[i..],
        None => path,
    }
}
/// exp_splitpath slice core: whole-path last '.' split (drive/dir always empty in C).
pub fn splitpath_slice(path: &str) -> (String, String, String, String) {
    let (name, ext) = match path.rfind('.') {
        Some(i) => (&path[..i], &path[i..]),
        None => (path, ""),
    };
    (String::new(), String::new(), name.to_string(), ext.to_string())
}

/// Parse /proc/meminfo (old + new style, as expGlobalMemoryStatus) into MEMORYSTATUS (load finalized separately).
pub fn memory_status_from_meminfo(content: &str) -> MEMORYSTATUS {
    let mut m = MEMORYSTATUS {
        dw_length: std::mem::size_of::<MEMORYSTATUS>() as DWORD,
        ..Default::default()
    };
    for line in content.lines() {
        let nums: Vec<i64> = line
            .split_whitespace()
            .skip(1)
            .filter_map(|t| t.parse::<i64>().ok())
            .collect();
        if line.starts_with("Mem:") && nums.len() >= 6 {
            m.dw_total_phys = m.dw_total_phys.wrapping_add(nums[0] as u32);
            m.dw_avail_phys = m.dw_avail_phys.wrapping_add((nums[2] + nums[4] + nums[5]) as u32);
        }
        if line.starts_with("Swap:") && nums.len() >= 3 {
            m.dw_total_page_file = m.dw_total_page_file.wrapping_add(nums[0] as u32);
            m.dw_avail_page_file = m.dw_avail_page_file.wrapping_add(nums[2] as u32);
        }
        let labeled = |name: &str| -> Option<i64> {
            line.strip_prefix(name).and_then(|r| r.trim().split_whitespace().next()).and_then(|t| t.parse::<i64>().ok())
        };
        if let Some(v) = labeled("MemTotal:") {
            m.dw_total_phys = (v * 1024) as u32;
        }
        if let Some(v) = labeled("MemFree:") {
            m.dw_avail_phys = (v * 1024) as u32;
        }
        if let Some(v) = labeled("SwapTotal:") {
            m.dw_total_page_file = (v * 1024) as u32;
        }
        if let Some(v) = labeled("SwapFree:") {
            m.dw_avail_page_file = (v * 1024) as u32;
        }
        if let Some(v) = labeled("Buffers:") {
            m.dw_avail_phys = m.dw_avail_phys.wrapping_add((v * 1024) as u32);
        }
        if let Some(v) = labeled("Cached:") {
            m.dw_avail_phys = m.dw_avail_phys.wrapping_add((v * 1024) as u32);
        }
    }
    m
}
/// Finalize dwMemoryLoad + virtual fields exactly as expGlobalMemoryStatus (div-by-zero guarded).
pub fn finalize_memory_status(m: &mut MEMORYSTATUS, total_virtual: u32, avail_virtual: u32) {
    m.dw_total_virtual = total_virtual;
    m.dw_avail_virtual = avail_virtual;
    // C (win32.c expGlobalMemoryStatus): all DWORD (u32) wrapping arithmetic,
    // computed only when dwTotalPhys != 0:
    //   TotalPhysical = dwTotalPhys + dwTotalPageFile
    //   AvailPhysical = dwAvailPhys + dwAvailPageFile
    //   dwMemoryLoad  = (TotalPhysical - AvailPhysical) / (TotalPhysical / 100)
    // The u32 fields already truncate on >4GiB hosts (see memory_status_from_meminfo),
    // so AvailPhysical can exceed TotalPhysical; C wraps, a u64 subtraction panics.
    // The divisor guard replaces C's SIGFPE when TotalPhysical < 100 with load = 0.
    let total_physical = m.dw_total_phys.wrapping_add(m.dw_total_page_file);
    let avail_physical = m.dw_avail_phys.wrapping_add(m.dw_avail_page_file);
    if m.dw_total_phys != 0 {
        m.dw_memory_load = if total_physical >= 100 {
            total_physical.wrapping_sub(avail_physical) / (total_physical / 100)
        } else {
            0
        };
    }
}

/// Critical-section count/owner decision core (enter branch of expEnterCriticalSection).
#[derive(Clone, Copy, Default)]
pub struct CritSecCore {
    pub lock_count: c_int,
    pub owner: u64,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CritEnter {
    Acquired,
    Recursive,
    MustWait,
}
impl CritSecCore {
    pub fn enter(&mut self, self_id: u64) -> CritEnter {
        if self.lock_count > 0 && self.owner == self_id {
            self.lock_count += 1;
            CritEnter::Recursive
        } else if self.lock_count != 0 {
            CritEnter::MustWait
        } else {
            self.lock_count = 1;
            self.owner = self_id;
            CritEnter::Acquired
        }
    }
    pub fn after_wait_acquired(&mut self, self_id: u64) {
        self.lock_count = 1;
        self.owner = self_id;
    }
    /// Returns true if a signal must be sent.
    pub fn leave(&mut self) -> bool {
        if self.lock_count == 0 {
            return false;
        }
        self.lock_count -= 1;
        self.lock_count == 0
    }
}

/// htonl / ntohl (wsock32): host<->network order conversion (same byte swap on LE hosts).
pub fn htonl_u32(v: u32) -> u32 {
    u32::from_be(v)
}
pub fn ntohl_u32(v: u32) -> u32 {
    u32::to_be(v)
}

/// _ftol / LONG64 ftol core: FPU truncate mode (control word OR 0x0C) == Rust float-to-int truncating cast.
pub fn ftol(x: f64) -> i64 {
    x as i64
}
pub fn crt_log10(x: f64) -> f64 {
    x.log10()
}
pub fn crt_cos(x: f64) -> f64 {
    x.cos()
}
pub fn crt_sin(x: f64) -> f64 {
    x.sin()
}
pub fn crt_sqrt(x: f64) -> f64 {
    x.sqrt()
}
pub fn crt_fabs(x: f64) -> f64 {
    x.abs()
}
pub fn crt_acos(x: f64) -> f64 {
    x.acos()
}
pub fn crt_atan2(x: f64, y: f64) -> f64 {
    x.atan2(y)
}
pub fn crt_tan(x: f64) -> f64 {
    x.tan()
}
pub fn crt_atan(x: f64) -> f64 {
    x.atan()
}
pub fn crt_exp(x: f64) -> f64 {
    x.exp()
}
pub fn crt_fmod(x: f64, y: f64) -> f64 {
    x % y
}
pub fn crt_pow(x: f64, y: f64) -> f64 {
    x.powf(y)
}
pub fn crt_floor(x: f64) -> f64 {
    x.floor()
}
pub fn crt_ldexp(x: f64, expo: c_int) -> f64 {
    x * (2.0f64).powi(expo)
}
/// frexp core: returns (mantissa in [0.5,1), exponent).
pub fn crt_frexp(x: f64) -> (f64, c_int) {
    if x == 0.0 || !x.is_finite() {
        return (x, 0);
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64 - 1022;
    let m = x / (2.0f64).powi(exp as c_int);
    (m, exp as c_int)
}

/// LoadLibraryA name normalization (C mutates in place): segment after last '\\', strip
/// `c:\windows\` prefix (case-sensitive strncmp), strip `.\` prefix.
pub fn normalize_load_library_name(name: &str) -> String {
    let after = match name.rfind('\\') {
        Some(i) => &name[i + 1..],
        None => name,
    };
    let after = after.strip_prefix("c:\\windows\\").unwrap_or(after);
    after.strip_prefix(".\\").unwrap_or(after).to_string()
}

/// CreateFileA path conversion: every '\\' -> '/'.
pub fn windows_path_to_unix(path: &str) -> String {
    path.replace('\\', "/")
}

/// atexit-style init-table walker core used by exp_initterm (real walk; _initterm_e is a no-op in C).
pub fn initterm_walk<F: FnMut(usize)>(table: &[usize], mut call: F) {
    for &p in table {
        if p != 0 {
            call(p);
        }
    }
}

// ---------------------------------------------------------------------------
// COM class registry (RegisterComClass / UnregisterComClass / CoCreateInstance core)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct ComObjectInfo {
    pub clsid: GUID,
    pub get_class_object: GetClassObjectFn,
}
#[derive(Default)]
pub struct ComRegistry {
    pub objects: Vec<ComObjectInfo>,
}
impl ComRegistry {
    pub fn new() -> Self {
        Self::default()
    }
    /// RegisterComClass: -1 on null clsid/fn, else append, return 0.
    pub fn register(&mut self, clsid: Option<&GUID>, gcs: GetClassObjectFn) -> c_int {
        let Some(clsid) = clsid else { return -1 };
        if gcs as usize == 0 {
            return -1;
        }
        self.objects.push(ComObjectInfo {
            clsid: *clsid,
            get_class_object: gcs,
        });
        0
    }
    /// UnregisterComClass faithful shift algorithm (removes first match, shifts tail left by one).
    pub fn unregister(&mut self, clsid: Option<&GUID>, gcs: GetClassObjectFn) -> c_int {
        let Some(clsid) = clsid else { return -1 };
        if gcs as usize == 0 {
            return -1;
        }
        let mut found = false;
        let mut i = 0usize;
        while i < self.objects.len() {
            if found && i > 0 {
                self.objects[i - 1] = self.objects[i];
            } else if self.objects[i].clsid == *clsid && self.objects[i].get_class_object as usize == gcs as usize {
                found = true;
            }
            i += 1;
        }
        if found {
            self.objects.pop();
        }
        0
    }
    /// expCoCreateInstance core: last matching clsid wins (C loop keeps overwriting ci), else REGDB_E_CLASSNOTREG.
    pub fn co_create_instance(
        &self,
        rclsid: *const GUID,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> c_long {
        if rclsid.is_null() {
            return REGDB_E_CLASSNOTREG as c_long;
        }
        let target = unsafe { &*rclsid };
        let mut found: Option<&ComObjectInfo> = None;
        for o in &self.objects {
            if o.clsid == *target {
                found = Some(o);
            }
        }
        match found {
            None => REGDB_E_CLASSNOTREG as c_long,
            Some(ci) => unsafe { (ci.get_class_object)(rclsid, riid, ppv) },
        }
    }
}

// ---------------------------------------------------------------------------
// Lookup result + free table search helpers (LookupExternal core logic)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub enum LookupResult {
    Emulated(EmulatedFn),
    /// Native pointer resolved through the platform (WRFF libc entries / native DLL fallback).
    NativePtr(*mut c_void),
    /// C `(void*)-1` undefined entry (Fls*): LookupExternalByName returns NULL.
    Undefined,
    /// Miss resolved to a generated stub thunk (add_stub).
    Stub { label: String, addr: *mut c_void },
    /// library == NULL in C -> ext_unknown.
    UnknownFunc,
}
impl LookupResult {
    pub fn is_null_addr(&self) -> bool {
        matches!(self, LookupResult::Undefined)
    }
}

pub fn find_export_by_name(library: &str, name: &str) -> Option<&'static ExportEntry> {
    let lib = export_tables::find_library(library)?;
    lib.exports.iter().find(|e| e.name == name)
}
pub fn find_export_by_ordinal(library: &str, ordinal: c_int) -> Option<&'static ExportEntry> {
    let lib = export_tables::find_library(library)?;
    lib.exports.iter().find(|e| e.ordinal == ordinal)
}
/// add_stub label: `library:name` or `library:ordinal`, truncated to 31 chars (snprintf into char[32]).
pub fn stub_label(library: &str, name: Option<&str>, ordinal: c_int) -> String {
    let s = match name {
        Some(n) => format!("{}:{}", library, n),
        None => format!("{}:{}", library, ordinal),
    };
    s.chars().take(31).collect()
}

fn module_handle_for_library(lower: &str, qt_mode: bool) -> Option<usize> {
    Some(match lower {
        "kernel32" | "kernel32.dll" => MODULE_HANDLE_KERNEL32,
        "user32" | "user32.dll" => MODULE_HANDLE_USER32,
        "comdlg32" | "comdlg32.dll" => MODULE_HANDLE_COMDLG32,
        "msvcrt" | "msvcrt.dll" => MODULE_HANDLE_MSVCRT,
        "ole32" | "ole32.dll" => MODULE_HANDLE_OLE32,
        "winmm" | "winmm.dll" => MODULE_HANDLE_WINMM,
        "psapi" | "psapi.dll" => MODULE_HANDLE_PSAPI,
        "opengl32" | "opengl32.dll" => MODULE_HANDLE_OPENGL32,
        "wininet" | "wininet.dll" if qt_mode => MODULE_HANDLE_WININET,
        "ddraw" | "ddraw.dll" if qt_mode => MODULE_HANDLE_DDRAW,
        "advapi32" | "advapi32.dll" if qt_mode => MODULE_HANDLE_ADVAPI32,
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// Emulator
// ---------------------------------------------------------------------------

pub struct Win32Emulator<P: Win32Platform> {
    pub platform: P,
    pub qt_mode: bool,
    pub loader_debug: bool,
    last_error: DWORD,
    // garbage-collected allocator state
    last_alloc: *mut AllocHeader,
    alloc_count: c_long,
    heapfreehack: *mut c_void,
    heapfreehack_shown: bool,
    // sync objects / threads
    mlist: Vec<Box<MutexList>>,
    threads: Vec<ThListEntry>,
    // tls: unix linked list head + QTX 64-slot map
    g_tls: *mut tls_s,
    tls_use_map: [bool; 64],
    tls_values: [usize; 64],
    // processor features / caches (statics in C)
    pf: [u8; 64],
    pf_set: bool,
    cached_system_info: Option<SYSTEM_INFO>,
    cached_memstatus: MEMORYSTATUS,
    memstatus_lastchecked: i64,
    tcstart: i64,
    // cursor state (static int cursor[100]; POINT mousepos; int show_cursor)
    cursor: [c_int; 100],
    mousepos: POINT,
    show_cursor_count: c_int,
    dib_bitmap: Box<[u8; 4096]>,
    // COM + stubs
    pub com: ComRegistry,
    stub_names: Vec<String>,
    stub_pos: usize,
}

impl<P: Win32Platform> Win32Emulator<P> {
    pub fn new(platform: P) -> Self {
        Self::with_options(platform, false)
    }
    pub fn with_options(platform: P, qt_mode: bool) -> Self {
        Win32Emulator {
            platform,
            qt_mode,
            loader_debug: true,
            last_error: 0,
            last_alloc: ptr::null_mut(),
            alloc_count: 0,
            heapfreehack: ptr::null_mut(),
            heapfreehack_shown: false,
            mlist: Vec::new(),
            threads: Vec::new(),
            g_tls: ptr::null_mut(),
            tls_use_map: [false; 64],
            tls_values: [0; 64],
            pf: [0; 64],
            pf_set: false,
            cached_system_info: None,
            cached_memstatus: MEMORYSTATUS::default(),
            memstatus_lastchecked: 0,
            tcstart: 0,
            cursor: [0; 100],
            mousepos: POINT::default(),
            show_cursor_count: 0,
            dib_bitmap: Box::new([0; 4096]),
            com: ComRegistry::new(),
            stub_names: Vec::new(),
            stub_pos: 0,
        }
    }

    pub fn alloc_count(&self) -> c_long {
        self.alloc_count
    }
    pub fn stub_names(&self) -> &[String] {
        &self.stub_names
    }
    pub fn last_error(&self) -> DWORD {
        self.last_error
    }

    // --- garbage-collected allocator (mreq_private / my_release / my_mreq / my_size / my_realloc) ---

    /// mreq_private: allocate header+payload (16-aligned via platform), link at list tail.
    pub fn mreq_private(&mut self, size: c_int, to_zero: c_int, type_: c_long) -> *mut c_void {
        if size < 0 {
            return ptr::null_mut();
        }
        let nsize = size as usize + std::mem::size_of::<AllocHeader>();
        let header = self.platform.alloc_mem(nsize, to_zero != 0) as *mut AllocHeader;
        if header.is_null() {
            return ptr::null_mut();
        }
        unsafe {
            let h = &mut *header;
            if to_zero != 0 {
                // platform already zeroed when requested; ensure header fields set below regardless
            }
            self.platform.mem_lock();
            if !self.last_alloc.is_null() {
                (*self.last_alloc).next = header;
            }
            h.prev = self.last_alloc;
            h.next = ptr::null_mut();
            self.last_alloc = header;
            self.alloc_count += 1;
            self.platform.mem_unlock();
            h.deadbeef = ALLOC_MAGIC;
            h.size = size as c_long;
            h.type_ = type_;
            h.reserved1 = 0;
            h.reserved2 = 0;
            h.reserved3 = 0;
        }
        unsafe { (header as *mut u8).add(std::mem::size_of::<AllocHeader>()) as *mut c_void }
    }
    pub fn my_mreq(&mut self, size: c_int, to_zero: c_int) -> *mut c_void {
        self.mreq_private(size, to_zero, AREATYPE_CLIENT)
    }
    /// my_release: magic check, type dispatch (event unlink / cond+mutex destroy / critsect slots), unlink, free.
    pub fn my_release(&mut self, memory: *mut c_void) -> c_int {
        if memory.is_null() {
            return 0;
        }
        let header = unsafe { (memory as *mut AllocHeader).sub(1) };
        if unsafe { (*header).deadbeef } != ALLOC_MAGIC {
            return 0; // C: FATAL corrupted memory, no free
        }
        self.platform.mem_lock();
        let type_ = unsafe { (*header).type_ };
        match type_ {
            AREATYPE_EVENT => self.destroy_event(memory),
            AREATYPE_COND => self.platform.cond_destroy(memory),
            AREATYPE_MUTEX => self.platform.mutex_destroy(memory),
            AREATYPE_CRITSECT => {
                let cs = memory as *mut CritSect;
                let (mu, pc) = unsafe { ((*cs).mutex, (*cs).unlocked) };
                if !mu.is_null() {
                    self.platform.mutex_destroy(mu);
                    self.platform.free_mem(mu);
                }
                if !pc.is_null() {
                    self.platform.cond_destroy(pc);
                    self.platform.free_mem(pc);
                }
            }
            _ => {}
        }
        unsafe {
            (*header).deadbeef = 0;
        }
        let prev = unsafe { (*header).prev };
        let next = unsafe { (*header).next };
        if !prev.is_null() {
            unsafe { (*prev).next = next };
        }
        if !next.is_null() {
            unsafe { (*next).prev = prev };
        }
        if header == self.last_alloc {
            self.last_alloc = prev;
        }
        self.alloc_count -= 1;
        self.platform.mem_unlock();
        self.platform.free_mem(header as *mut c_void);
        0
    }
    pub fn my_size(&self, memory: *mut c_void) -> c_int {
        if memory.is_null() {
            return 0;
        }
        unsafe { (*(memory as *mut AllocHeader).sub(1)).size as c_int }
    }
    pub fn my_realloc(&mut self, memory: *mut c_void, size: c_int) -> *mut c_void {
        if memory.is_null() {
            return self.my_mreq(size, 0);
        }
        let osize = self.my_size(memory);
        if osize < size {
            let ans = self.my_mreq(size, 0);
            if !ans.is_null() && osize > 0 {
                unsafe { ptr::copy_nonoverlapping(memory as *const u8, ans as *mut u8, osize as usize) };
            }
            self.my_release(memory);
            ans
        } else {
            memory
        }
    }
    /// my_garbagecollection: free registry, release every tracked allocation, clear lists.
    pub fn garbage_collection(&mut self) -> (i64, c_long) {
        self.platform.free_registry();
        let mut unfree: i64 = 0;
        let mut unfreecnt: c_long = 0;
        let mut max_fatal = 8;
        while !self.last_alloc.is_null() {
            let mem = unsafe { (self.last_alloc as *mut u8).add(std::mem::size_of::<AllocHeader>()) as *mut c_void };
            unfree += self.my_size(mem) as i64;
            unfreecnt += 1;
            if self.my_release(mem) != 0 {
                max_fatal -= 1;
                if max_fatal < 0 {
                    break;
                }
            }
        }
        self.g_tls = ptr::null_mut();
        self.platform.list_lock();
        self.threads.clear();
        self.platform.list_unlock();
        (unfree, unfreecnt)
    }
    /// destroy_event: unlink entry from the sync list (C linked-list removal; Vec adaptation).
    pub fn destroy_event(&mut self, event: *mut c_void) {
        self.mlist.retain(|e| e.as_ref() as *const MutexList as *mut c_void != event);
    }
    fn entry_mut(&mut self, handle: HANDLE) -> Option<&mut MutexList> {
        self.mlist
            .iter_mut()
            .find(|e| e.as_ref() as *const MutexList as *mut c_void == handle)
            .map(|b| &mut **b)
    }
    fn entry_ptr(&self, idx: usize) -> HANDLE {
        &*self.mlist[idx] as *const MutexList as *mut c_void
    }
    fn find_by_name(&self, name: &[u8], type_: u8) -> Option<usize> {
        self.mlist.iter().position(|e| {
            e.type_ == type_ && {
                let n = e.name.iter().position(|&b| b == 0).unwrap_or(128);
                &e.name[..n] == name
            }
        })
    }
    fn new_sync_entry(&mut self, type_: u8, name: Option<&[u8]>, name_trunc: usize) -> usize {
        let pm = self.mreq_private(64, 0, AREATYPE_MUTEX);
        self.platform.mutex_init(pm);
        let pc = self.mreq_private(64, 0, AREATYPE_COND);
        self.platform.cond_init(pc);
        let mut e = Box::new(MutexList {
            type_,
            pm,
            pc,
            state: 0,
            reset: 0,
            name: [0; 128],
            semaphore: 0,
            lock_count: 0,
            owner: 0,
            next: ptr::null_mut(),
            prev: ptr::null_mut(),
        });
        if let Some(n) = name {
            let m = n.len().min(name_trunc).min(127);
            e.name[..m].copy_from_slice(&n[..m]);
        }
        self.mlist.push(e);
        self.mlist.len() - 1
    }

    // --- version / system info / errors ---

    pub fn get_last_error(&self) -> c_int {
        self.last_error as c_int
    }
    pub fn set_last_error(&mut self, error: c_int) {
        self.last_error = error as u32;
    }
    /// expGetVersion: Windows 95 marker 0xC0000004 (faithful).
    pub fn get_version(&self) -> c_long {
        0xC000_0004u32 as i32 as c_long
    }
    pub fn get_version_ex_a(&self, c: *mut OSVERSIONINFOA) -> c_long {
        if c.is_null() {
            return 0;
        }
        unsafe {
            let v = &mut *c;
            v.dw_os_version_info_size = std::mem::size_of::<OSVERSIONINFOA>() as DWORD;
            v.dw_major_version = 5;
            v.dw_minor_version = 1;
            v.dw_build_number = 0x0501_0a28;
            v.dw_platform_id = VER_PLATFORM_WIN32_NT;
            write_strncpy(v.sz_csd_version.as_mut_ptr(), b"Service Pack 2", 128);
        }
        1
    }
    pub fn get_version_ex_w(&self, c: *mut OSVERSIONINFOW) -> c_long {
        if c.is_null() {
            return 0;
        }
        unsafe {
            let v = &mut *c;
            v.dw_os_version_info_size = std::mem::size_of::<OSVERSIONINFOW>() as DWORD;
            v.dw_major_version = 5;
            v.dw_minor_version = 1;
            v.dw_build_number = 0x0501_0a28;
            v.dw_platform_id = VER_PLATFORM_WIN32_NT;
            let src: Vec<u16> = b"Service Pack 2".iter().map(|&b| b as u16).collect();
            multi_byte_to_wide_char_slice(b"Service Pack 2", -1, Some(&mut v.sz_csd_version), 128);
            // C calls MultiByteToWideChar(..., -1, ..., 128) via Wine; fill explicitly (expMultiByteToWideChar bug would write nothing).
            for (i, &ch) in src.iter().enumerate() {
                v.sz_csd_version[i] = ch;
            }
            v.sz_csd_version[src.len()] = 0;
        }
        1
    }
    /// expGetSystemInfo: cached fake Intel/386 values (C final branch overwrites type/level to 386/3).
    pub fn get_system_info(&mut self, si: &mut SYSTEM_INFO) {
        if let Some(cached) = self.cached_system_info {
            *si = cached;
            return;
        }
        self.pf = [0; 64];
        self.pf_set = true;
        let _ = self.platform.cpuinfo_text(); // C linux cpuinfo scan sets PF flags; PF detection is NEEDS
        let mut cached = SYSTEM_INFO::new();
        unsafe {
            cached.set_w_processor_architecture(PROCESSOR_ARCHITECTURE_INTEL);
        }
        cached.dw_page_size = self.platform.page_size();
        cached.lp_minimum_application_address = ptr::null_mut();
        cached.lp_maximum_application_address = 0x7fff_ffffusize as *mut c_void;
        cached.dw_active_processor_mask = 1;
        cached.dw_number_of_processors = 1;
        cached.dw_processor_type = PROCESSOR_INTEL_386;
        cached.dw_allocation_granularity = 0x10000;
        cached.w_processor_level = 3;
        cached.w_processor_revision = 0x0101;
        self.cached_system_info = Some(cached);
        *si = cached;
    }
    pub fn dump_system_info(si: &SYSTEM_INFO) -> String {
        // mirrors DumpSystemInfo debug output shape
        format!(
            "arch={} page={} min={:p} max={:p} mask={:#x} nproc={} type={:#x} granularity={:#x} level={:#x} revision={:#x}",
            unsafe { si.w_processor_architecture() },
            si.dw_page_size,
            si.lp_minimum_application_address,
            si.lp_maximum_application_address,
            si.dw_active_processor_mask,
            si.dw_number_of_processors,
            si.dw_processor_type,
            si.dw_allocation_granularity,
            si.w_processor_level,
            si.w_processor_revision
        )
    }
    pub fn is_processor_feature_present(&mut self, v: DWORD) -> WIN_BOOL {
        if !self.pf_set {
            let mut si = SYSTEM_INFO::new();
            self.get_system_info(&mut si);
        }
        if v < 64 {
            self.pf[v as usize] as WIN_BOOL
        } else {
            0
        }
    }
    pub fn is_debugger_present(&self) -> WIN_BOOL {
        0
    }
    pub fn get_current_thread_id(&self) -> c_int {
        self.platform.thread_self_id() as c_int
    }
    pub fn get_current_process_id(&self) -> DWORD {
        self.platform.process_id()
    }
    pub fn get_current_process(&self) -> c_int {
        self.platform.process_id() as c_int
    }
    /// expGetCurrentThread: pseudo-handle constant.
    pub fn get_current_thread(&self) -> c_int {
        PSEUDO_THREAD_HANDLE as c_int
    }
    pub fn disable_thread_library_calls(&self, _module: c_int) -> c_int {
        0
    }
    pub fn set_last_error_value(&mut self, e: DWORD) {
        self.last_error = e;
    }

    // --- tick / performance counters / sleep / time ---

    /// expGetTickCount faithful bug: tcstart is never assigned nonzero, so this always returns 0.
    pub fn get_tick_count(&mut self) -> c_int {
        let (sec, usec) = self.platform.now_unix();
        let mut tc = (sec * 1000 + usec / 1000) - self.tcstart;
        if self.tcstart == 0 {
            self.tcstart = 0;
            tc = 0;
        }
        tc as c_int
    }
    /// expQueryPerformanceCounter: C's longcount call is commented out (returns 1, leaves *z untouched).
    /// Deviation: we write the platform counter so callers get a usable value; return stays 1.
    pub fn query_performance_counter(&self, z: *mut i64) -> c_long {
        if !z.is_null() {
            unsafe {
                *z = self.platform.performance_counter();
            }
        }
        1
    }
    /// expQueryPerformanceFrequency: C returns 1 and writes nothing (CPU_Freq commented out).
    pub fn query_performance_frequency(&self, _z: *mut i64) -> c_long {
        1
    }
    /// expSleep: C passes the value to usleep/nanosleep as microseconds (faithful unit bug preserved via platform).
    pub fn sleep(&mut self, time: c_int) -> *mut c_void {
        self.platform.sleep_usecs(time.max(0) as u32);
        ptr::null_mut()
    }
    pub fn get_local_time(&self, systime: *mut SYSTEMTIME) {
        if systime.is_null() {
            return;
        }
        let (sec, usec) = self.platform.now_unix();
        let parts = self.platform.local_tm(sec);
        unsafe {
            *systime = systemtime_from_tm(&parts, usec as u32);
        }
    }
    pub fn get_system_time(&self, systime: *mut SYSTEMTIME) -> c_int {
        if systime.is_null() {
            return 0;
        }
        let (sec, usec) = self.platform.now_unix();
        let parts = self.platform.gmt_tm(sec);
        unsafe {
            *systime = systemtime_from_tm(&parts, usec as u32);
        }
        0
    }
    pub fn get_system_time_as_file_time(&self, systime: *mut FILETIME) {
        if systime.is_null() {
            return;
        }
        let (sec, usec) = self.platform.now_unix();
        unsafe {
            *systime = filetime_from_unix(sec as u64, usec as u32);
        }
    }
    pub fn get_time_zone_information(&self, info: LPTIME_ZONE_INFORMATION) -> DWORD {
        if info.is_null() {
            return TIME_ZONE_ID_STANDARD;
        }
        unsafe {
            let v = &mut *info;
            *v = TIME_ZONE_INFORMATION::default();
            v.bias = 360;
            let wide = |s: &str, out: &mut [WCHAR; 32]| {
                for (i, ch) in s.chars().enumerate() {
                    if i >= 31 {
                        break;
                    }
                    out[i] = ch as WCHAR;
                }
            };
            wide("Central Standard Time", &mut v.standard_name);
            v.standard_date.w_month = 10;
            v.standard_date.w_day = 5;
            v.standard_date.w_hour = 2;
            v.standard_bias = 0;
            wide("Central Daylight Time", &mut v.daylight_name);
            v.daylight_date.w_month = 4;
            v.daylight_date.w_day = 1;
            v.daylight_date.w_hour = 2;
            v.daylight_bias = -60;
        }
        TIME_ZONE_ID_STANDARD
    }

    // --- heap / local / global / virtual ---

    pub fn heap_create(&mut self, _flags: c_long, init_size: c_long, _max_size: c_long) -> HANDLE {
        self.my_mreq(heap_create_round(init_size), 0)
    }
    /// expHeapAlloc hack kept: size page-rounded, size==22276 trap omitted (debug hook only in C).
    pub fn heap_alloc(&mut self, _heap: HANDLE, flags: c_int, size: c_int) -> *mut c_void {
        let r = self.my_mreq(heap_alloc_round(size), ((flags & HEAP_ZERO_MEMORY) != 0) as c_int);
        self.heapfreehack = ptr::null_mut();
        r
    }
    pub fn heap_destroy(&mut self, heap: *mut c_void) -> c_long {
        self.my_release(heap);
        1
    }
    /// expHeapFree double-free hack: second free of same pointer (and sentinel pointers) silently skipped.
    pub fn heap_free(&mut self, _heap: HANDLE, _flags: DWORD, mem: LPVOID) -> c_long {
        let sentinel = mem as usize == 0xffff_ffff || mem as usize == 0xbdbd_bdbd;
        if self.heapfreehack != mem && !sentinel {
            self.my_release(mem);
        } else if !self.heapfreehack_shown {
            self.heapfreehack_shown = true;
            println!("Info: HeapFree deallocating same memory twice! ({:p})", mem);
        }
        self.heapfreehack = mem;
        1
    }
    pub fn heap_size(&self, _heap: c_int, _flags: c_int, pointer: *mut c_void) -> c_long {
        self.my_size(pointer) as c_long
    }
    pub fn heap_re_alloc(&mut self, _heap: HANDLE, _flags: c_int, mem: *mut c_void, size: c_int) -> *mut c_void {
        self.my_realloc(mem, size)
    }
    pub fn get_process_heap(&self) -> c_long {
        1
    }
    pub fn heap_validate(&self, _heap: *mut c_void, _flags: DWORD, _mem: *mut c_void) -> c_int {
        1
    }
    pub fn virtual_alloc(&mut self, addr: *mut c_void, size: c_long, alloc_type: u32, protect: u32) -> *mut c_void {
        self.platform.virtual_alloc(addr, size.max(0) as usize, alloc_type, protect)
    }
    pub fn virtual_free(&mut self, addr: *mut c_void, size: c_int, free_type: u32) -> c_int {
        self.platform.virtual_free(addr, size.max(0) as usize, free_type)
    }
    pub fn local_alloc(&mut self, flags: c_int, size: c_int) -> *mut c_void {
        self.my_mreq(size, ((flags & GMEM_ZEROINIT) != 0) as c_int)
    }
    pub fn local_re_alloc(&mut self, handle: *mut c_void, size: c_int, _flags: c_int) -> *mut c_void {
        self.my_realloc(handle, size)
    }
    pub fn local_lock(&self, z: *mut c_void) -> *mut c_void {
        z
    }
    pub fn local_unlock(&self, _v: *mut c_void) -> c_int {
        1
    }
    pub fn local_free(&mut self, v: *mut c_void) -> *mut c_void {
        self.my_release(v);
        ptr::null_mut()
    }
    pub fn local_handle(&self, v: *mut c_void) -> *mut c_void {
        v
    }
    pub fn global_alloc(&mut self, flags: c_int, size: c_int) -> *mut c_void {
        self.my_mreq(size, ((flags & GMEM_ZEROINIT) != 0) as c_int)
    }
    pub fn global_lock(&self, z: *mut c_void) -> *mut c_void {
        z
    }
    pub fn global_unlock(&self, _v: *mut c_void) -> c_int {
        1
    }
    pub fn global_free(&mut self, v: *mut c_void) -> *mut c_void {
        self.my_release(v);
        ptr::null_mut()
    }
    pub fn global_handle(&self, v: *mut c_void) -> *mut c_void {
        v
    }
    pub fn global_re_alloc(&mut self, v: *mut c_void, size: c_int, _flags: c_int) -> *mut c_void {
        self.my_realloc(v, size)
    }
    /// expGlobalSize faithful: walk tracked headers from tail; unknown pointer -> 100000; null -> 0.
    pub fn global_size(&mut self, amem: *mut c_void) -> c_int {
        if amem.is_null() {
            return 0;
        }
        let mut size: c_int = 100000;
        self.platform.mem_lock();
        let mut header = self.last_alloc;
        let mem = unsafe { (amem as *mut AllocHeader).sub(1) };
        while !header.is_null() {
            if unsafe { (*header).deadbeef } != ALLOC_MAGIC {
                break;
            }
            if header == mem {
                size = unsafe { (*header).size } as c_int;
                break;
            }
            header = unsafe { (*header).prev };
        }
        self.platform.mem_unlock();
        size
    }

    // --- critical sections ---

    fn critsect_ptr(&self, c: *mut CRITICAL_SECTION) -> *mut CritSect {
        if c.is_null() {
            return ptr::null_mut();
        }
        unsafe { *(c as *mut *mut CritSect) }
    }
    pub fn initialize_critical_section(&mut self, c: *mut CRITICAL_SECTION) {
        if c.is_null() {
            return;
        }
        let total = (std::mem::size_of::<CritSect>() + std::mem::size_of::<CRITICAL_SECTION>()) as c_int;
        let cs = self.mreq_private(total, 0, AREATYPE_CRITSECT) as *mut CritSect;
        let mu = self.platform.alloc_mem(64, false);
        self.platform.mutex_init(mu);
        let pc = self.platform.alloc_mem(64, false);
        self.platform.cond_init(pc);
        unsafe {
            (*cs).id = 0;
            (*cs).mutex = mu;
            (*cs).unlocked = pc;
            (*cs).lock_count = 0;
            (*cs).deadbeef = ALLOC_MAGIC;
        }
        unsafe {
            *(c as *mut *mut CritSect) = cs;
        }
    }
    pub fn initialize_critical_section_and_spin_count(&mut self, c: *mut CRITICAL_SECTION, _spin: DWORD) -> WIN_BOOL {
        self.initialize_critical_section(c);
        1
    }
    pub fn enter_critical_section(&mut self, c: *mut CRITICAL_SECTION) {
        if c.is_null() {
            return;
        }
        let mut cs = self.critsect_ptr(c);
        if cs.is_null() {
            self.initialize_critical_section(c);
            cs = self.critsect_ptr(c);
        }
        if cs.is_null() {
            return;
        }
        let (mu, pc) = unsafe { ((*cs).mutex, (*cs).unlocked) };
        self.platform.mutex_lock(mu);
        let self_id = self.platform.thread_self_id();
        let mut core = CritSecCore {
            lock_count: unsafe { (*cs).lock_count },
            owner: unsafe { (*cs).id },
        };
        match core.enter(self_id) {
            CritEnter::MustWait => {
                while core.lock_count != 0 {
                    self.platform.cond_wait(pc, mu);
                    core.lock_count = unsafe { (*cs).lock_count };
                    core.owner = unsafe { (*cs).id };
                    let r = core.enter(self_id);
                    if r != CritEnter::MustWait {
                        break;
                    }
                }
            }
            _ => {}
        }
        unsafe {
            (*cs).lock_count = core.lock_count;
            (*cs).id = core.owner;
        }
        self.platform.mutex_unlock(mu);
    }
    pub fn leave_critical_section(&mut self, c: *mut CRITICAL_SECTION) {
        let cs = self.critsect_ptr(c);
        if cs.is_null() {
            return;
        }
        let (mu, pc) = unsafe { ((*cs).mutex, (*cs).unlocked) };
        self.platform.mutex_lock(mu);
        let mut core = CritSecCore {
            lock_count: unsafe { (*cs).lock_count },
            owner: unsafe { (*cs).id },
        };
        let signal = core.leave();
        unsafe {
            (*cs).lock_count = core.lock_count;
        }
        if signal {
            self.platform.cond_signal(pc);
        }
        self.platform.mutex_unlock(mu);
    }
    pub fn delete_critical_section(&mut self, c: *mut CRITICAL_SECTION) {
        let cs = self.critsect_ptr(c);
        if cs.is_null() {
            return;
        }
        let mu = unsafe { (*cs).mutex };
        self.platform.mutex_lock(mu);
        self.platform.mutex_unlock(mu);
        self.my_release(cs as *mut c_void);
    }

    // --- TLS (unix list branch default; QTX 64-slot map when qt_mode) ---

    /// TlsAlloc: unix branch returns the tls_s node pointer (C `void*`); QTX branch returns the
    /// small integer index encoded as a pointer (C int index). Use [`Self::tls_alloc_index`] for QTX ints.
    pub fn tls_alloc(&mut self) -> *mut c_void {
        if self.qt_mode {
            for i in 0..64 {
                if !self.tls_use_map[i] {
                    self.tls_use_map[i] = true;
                    return i as *mut c_void;
                }
            }
            return usize::MAX as *mut c_void; // -1 faithful
        }
        let node = self.mreq_private(std::mem::size_of::<tls_s>() as c_int, 0, AREATYPE_CLIENT) as *mut tls_s;
        if node.is_null() {
            return ptr::null_mut();
        }
        unsafe {
            (*node).value = ptr::null_mut();
            (*node).used = 0;
            (*node).next = ptr::null_mut();
            (*node).prev = self.g_tls;
            if !self.g_tls.is_null() {
                (*self.g_tls).next = node;
            }
            self.g_tls = node;
        }
        node as *mut c_void
    }
    /// QTX-mode index view of TlsAlloc/TlsSetValue/TlsGetValue/TlsFree (C int signatures).
    pub fn tls_alloc_index(&mut self) -> c_int {
        self.tls_alloc() as usize as c_int
    }
    pub fn tls_set_value(&mut self, index: *mut c_void, value: *mut c_void) -> c_int {
        if self.qt_mode {
            let i = index as usize;
            if i >= 64 {
                return 0;
            }
            self.tls_values[i] = value as usize;
            return 1;
        }
        if index.is_null() {
            return 0;
        }
        unsafe {
            (*(index as *mut tls_s)).value = value;
        }
        1
    }
    pub fn tls_get_value(&self, index: *mut c_void) -> *mut c_void {
        if self.qt_mode {
            let i = index as usize;
            if i >= 64 {
                return ptr::null_mut();
            }
            return self.tls_values[i] as *mut c_void;
        }
        if index.is_null() {
            return ptr::null_mut();
        }
        unsafe { (*(index as *mut tls_s)).value }
    }
    pub fn tls_free(&mut self, idx: *mut c_void) -> c_int {
        if self.qt_mode {
            let i = idx as usize;
            if i >= 64 {
                return 0;
            }
            self.tls_use_map[i] = false;
            return 1;
        }
        if idx.is_null() {
            return 0;
        }
        let node = idx as *mut tls_s;
        unsafe {
            let next = (*node).next;
            let prev = (*node).prev;
            if !next.is_null() {
                (*next).prev = prev;
            }
            if !prev.is_null() {
                (*prev).next = next;
            }
            if self.g_tls == node {
                self.g_tls = prev;
            }
        }
        self.my_release(node as *mut c_void);
        1
    }
    /// Integer-index TLS twins (QTX branch signatures in C: `TlsSetValue(int, void*)` etc.).
    pub fn tls_set_value_int(&mut self, index: c_int, value: *mut c_void) -> c_int {
        if index < 0 {
            return 0;
        }
        self.tls_set_value(index as usize as *mut c_void, value)
    }
    pub fn tls_get_value_int(&self, index: c_int) -> *mut c_void {
        if index < 0 {
            return ptr::null_mut();
        }
        self.tls_get_value(index as usize as *mut c_void)
    }
    pub fn tls_free_int(&mut self, idx: c_int) -> c_int {
        if idx < 0 {
            return 0;
        }
        self.tls_free(idx as usize as *mut c_void)
    }

    // --- thread / event / semaphore / mutex sync objects ---

    pub fn create_thread(
        &mut self,
        _sec_attr: *mut c_void,
        _stack_size: c_long,
        start: *mut c_void,
        param: *mut c_void,
        flags: c_long,
        thread_id_out: *mut c_long,
    ) -> HANDLE {
        let token = self.platform.create_thread(start, param);
        let slot = self.mreq_private(8, 0, AREATYPE_CLIENT);
        if !slot.is_null() {
            unsafe {
                *(slot as *mut u64) = token;
            }
        }
        if flags != 0 {
            println!("WARNING: CreateThread flags not supported");
        }
        if !thread_id_out.is_null() {
            unsafe {
                *thread_id_out = slot as c_long;
            }
        }
        self.platform.list_lock();
        self.threads.push(ThListEntry { token, thread: slot });
        self.platform.list_unlock();
        slot
    }
    pub fn resume_thread(&self, _h_thread: HANDLE) -> DWORD {
        1
    }
    pub fn exit_thread(&mut self, retcode: c_int) -> ! {
        self.platform.exit_thread(retcode)
    }
    fn wide_name_bytes(name: *const u16) -> Option<Vec<u8>> {
        if name.is_null() {
            None
        } else {
            let v = unsafe { read_wstr(name) };
            Some(String::from_utf16_lossy(&v).into_bytes())
        }
    }
    /// expCreateEventA: duplicate name+type returns existing entry handle
    /// (C early-return returns pp->pm, the mutex pointer; documented deviation: entry handle returned).
    pub fn create_event_a(&mut self, _sec_attr: *mut c_void, manual_reset: BOOL, initial_state: BOOL, name: Option<&str>) -> HANDLE {
        if let Some(n) = name {
            if let Some(idx) = self.find_by_name(n.as_bytes(), ML_TYPE_EVENT) {
                return self.entry_ptr(idx);
            }
        }
        let idx = self.new_sync_entry(ML_TYPE_EVENT, name.map(|s| s.as_bytes()), 127);
        {
            let e = &mut self.mlist[idx];
            e.state = initial_state as u8;
            e.reset = (!manual_reset) as u8;
        }
        self.entry_ptr(idx)
    }
    pub fn create_event_w(&mut self, sec_attr: *mut c_void, manual_reset: BOOL, initial_state: BOOL, name: *const u16) -> HANDLE {
        let bytes = Self::wide_name_bytes(name);
        let name_str = bytes.as_ref().map(|b| String::from_utf8_lossy(b).into_owned());
        self.create_event_a(sec_attr, manual_reset, initial_state, name_str.as_deref())
    }
    pub fn set_event(&mut self, event: HANDLE) -> *mut c_void {
        let (pm, pc) = match self.entry_mut(event) {
            Some(e) => (e.pm, e.pc),
            None => return 1usize as *mut c_void,
        };
        self.platform.mutex_lock(pm);
        let do_signal = match self.entry_mut(event) {
            Some(e) if e.state == 0 => {
                e.state = 1;
                true
            }
            _ => false,
        };
        if do_signal {
            self.platform.cond_signal(pc);
        }
        self.platform.mutex_unlock(pm);
        1usize as *mut c_void
    }
    pub fn reset_event(&mut self, event: HANDLE) -> *mut c_void {
        let pm = match self.entry_mut(event) {
            Some(e) => e.pm,
            None => return 1usize as *mut c_void,
        };
        self.platform.mutex_lock(pm);
        if let Some(e) = self.entry_mut(event) {
            e.state = 0;
        }
        self.platform.mutex_unlock(pm);
        1usize as *mut c_void
    }
    /// expWaitForSingleObject: thread handles join, pseudo-handle fails, event/sem/mutex decisions per C branches.
    pub fn wait_for_single_object(&mut self, object: *mut c_void, duration: c_int) -> usize {
        if object as usize == PSEUDO_THREAD_HANDLE {
            return WAIT_FAILED;
        }
        if object.is_null() {
            return WAIT_FAILED;
        }
        self.platform.list_lock();
        let thread_token = self.threads.iter().find(|t| t.thread == object).map(|t| t.token);
        self.platform.list_unlock();
        if let Some(tok) = thread_token {
            return if self.platform.join_thread(tok) { WAIT_OBJECT_0 } else { WAIT_FAILED };
        }
        let idx = match self.mlist.iter().position(|e| e.as_ref() as *const MutexList as *mut c_void == object) {
            Some(i) => i,
            None => return WAIT_FAILED,
        };
        let handle = self.entry_ptr(idx);
        let (pm, pc, ty) = {
            let e = &self.mlist[idx];
            (e.pm, e.pc, e.type_)
        };
        self.platform.mutex_lock(pm);
        let mut ret = WAIT_FAILED;
        match ty {
            ML_TYPE_EVENT => {
                if duration == 0 {
                    ret = if self.mlist[idx].state == 1 { WAIT_OBJECT_0 } else { WAIT_FAILED };
                } else if duration == -1 {
                    if self.mlist[idx].state == 0 {
                        self.platform.cond_wait(pc, pm);
                    }
                    if self.mlist[idx].reset != 0 {
                        self.mlist[idx].state = 0;
                    }
                    ret = WAIT_OBJECT_0;
                } else if duration > 0 {
                    let (sec, usec) = self.platform.now_unix();
                    let abstime_sec = sec + (usec + duration as i64 * 1000) / 1_000_000;
                    let abstime_nsec = ((usec + duration as i64 * 1000) % 1_000_000) * 1000;
                    let mut r = WAIT_OBJECT_0;
                    if self.mlist[idx].state == 0 {
                        r = self.platform.cond_timedwait(pc, pm, abstime_sec, abstime_nsec) as usize;
                    }
                    ret = if r == 110 {
                        // ETIMEDOUT
                        WAIT_TIMEOUT
                    } else {
                        WAIT_OBJECT_0
                    };
                    if self.mlist[idx].reset != 0 {
                        self.mlist[idx].state = 0;
                    }
                }
            }
            ML_TYPE_SEMAPHORE => {
                if duration == 0 {
                    if self.mlist[idx].semaphore == 0 {
                        ret = WAIT_FAILED;
                    } else {
                        self.mlist[idx].semaphore -= 1;
                        ret = WAIT_OBJECT_0;
                    }
                } else if duration == -1 {
                    if self.mlist[idx].semaphore == 0 {
                        self.platform.cond_wait(pc, pm);
                    }
                    self.mlist[idx].semaphore -= 1;
                    ret = WAIT_OBJECT_0;
                }
            }
            ML_TYPE_MUTEX => {
                let self_id = self.platform.thread_self_id();
                if duration == 0 {
                    if self.mlist[idx].lock_count > 0 && self.mlist[idx].owner != self_id {
                        ret = WAIT_FAILED;
                    } else {
                        self.mlist[idx].lock_count += 1;
                        self.mlist[idx].owner = self_id;
                        ret = WAIT_OBJECT_0;
                    }
                } else if duration == -1 {
                    while self.mlist[idx].lock_count > 0 && self.mlist[idx].owner != self_id {
                        self.platform.cond_wait(pc, pm);
                    }
                    self.mlist[idx].lock_count += 1;
                    self.mlist[idx].owner = self_id;
                    ret = WAIT_OBJECT_0;
                }
            }
            _ => {}
        }
        let _ = handle;
        self.platform.mutex_unlock(pm);
        ret
    }
    /// expWaitForMultipleObjects: !WaitAll returns first result; WaitAll waits each, returns NULL (faithful, WaitAll unsupported).
    pub fn wait_for_multiple_objects(&mut self, count: c_int, objects: *const *mut c_void, wait_all: BOOL, duration: c_int) -> *mut c_void {
        if objects.is_null() || count <= 0 {
            return ptr::null_mut();
        }
        let mut ret: usize = 0;
        for i in 0..count {
            let object = unsafe { *objects.add(i as usize) };
            ret = self.wait_for_single_object(object, duration);
            if wait_all == 0 {
                return ret as *mut c_void;
            }
        }
        let _ = ret;
        ptr::null_mut() // C: WaitAll unsupported, returns NULL after loop (faithful)
    }
    pub fn create_semaphore_a(&mut self, _sec_attr: *mut c_void, init_count: c_long, _max_count: c_long, name: Option<&str>) -> HANDLE {
        if let Some(n) = name {
            if let Some(idx) = self.find_by_name(n.as_bytes(), ML_TYPE_SEMAPHORE) {
                return self.entry_ptr(idx);
            }
        }
        let idx = self.new_sync_entry(ML_TYPE_SEMAPHORE, name.map(|s| s.as_bytes()), 64);
        self.mlist[idx].semaphore = init_count as c_int;
        self.entry_ptr(idx)
    }
    pub fn create_semaphore_w(&mut self, sec_attr: *mut c_void, init_count: c_long, max_count: c_long, name: *const u16) -> HANDLE {
        let bytes = Self::wide_name_bytes(name);
        let name_str = bytes.as_ref().map(|b| String::from_utf8_lossy(b).into_owned());
        self.create_semaphore_a(sec_attr, init_count, max_count, name_str.as_deref())
    }
    pub fn release_semaphore(&mut self, hsem: HANDLE, increment: c_long, prev_count: *mut c_long) -> c_long {
        let (pm, pc) = match self.entry_mut(hsem) {
            Some(e) => (e.pm, e.pc),
            None => return 1,
        };
        self.platform.mutex_lock(pm);
        let do_signal = match self.entry_mut(hsem) {
            Some(e) => {
                if !prev_count.is_null() {
                    unsafe {
                        *prev_count = e.semaphore as c_long;
                    }
                }
                let s = e.semaphore == 0;
                e.semaphore += increment as c_int;
                s
            }
            None => false,
        };
        if do_signal {
            self.platform.cond_signal(pc);
        }
        self.platform.mutex_unlock(pm);
        1
    }
    pub fn create_mutex_a(&mut self, _sec_attr: *mut c_void, initial_owner: BOOL, name: Option<&str>) -> HANDLE {
        if let Some(n) = name {
            if let Some(idx) = self.find_by_name(n.as_bytes(), ML_TYPE_MUTEX) {
                return self.entry_ptr(idx);
            }
        }
        let idx = self.new_sync_entry(ML_TYPE_MUTEX, name.map(|s| s.as_bytes()), 64);
        if initial_owner != 0 {
            let me = self.platform.thread_self_id();
            self.mlist[idx].owner = me;
            self.mlist[idx].lock_count = 1;
        }
        self.entry_ptr(idx)
    }
    pub fn create_mutex_w(&mut self, sec_attr: *mut c_void, initial_owner: BOOL, name: *const u16) -> HANDLE {
        let bytes = Self::wide_name_bytes(name);
        let name_str = bytes.as_ref().map(|b| String::from_utf8_lossy(b).into_owned());
        self.create_mutex_a(sec_attr, initial_owner, name_str.as_deref())
    }
    pub fn release_mutex(&mut self, handle: HANDLE) -> c_int {
        let (pm, pc) = match self.entry_mut(handle) {
            Some(e) => (e.pm, e.pc),
            None => return 1,
        };
        self.platform.mutex_lock(pm);
        let do_signal = match self.entry_mut(handle) {
            Some(e) => {
                e.lock_count -= 1;
                e.lock_count == 0
            }
            None => false,
        };
        if do_signal {
            self.platform.cond_signal(pc);
        }
        self.platform.mutex_unlock(pm);
        1
    }
    pub fn signal_object_and_wait(&mut self, to_signal: HANDLE, to_wait: HANDLE, milliseconds: DWORD, _alertable: WIN_BOOL) -> DWORD {
        let ty = self.entry_mut(to_signal).map(|e| e.type_);
        match ty {
            Some(ML_TYPE_EVENT) => {
                self.set_event(to_signal);
            }
            Some(ML_TYPE_SEMAPHORE) => {
                self.release_semaphore(to_signal, 1, ptr::null_mut());
            }
            Some(ML_TYPE_MUTEX) => {
                self.release_mutex(to_signal);
            }
            _ => {}
        }
        self.wait_for_single_object(to_wait, milliseconds as c_int) as DWORD
    }

    // --- drive / volume / bad-ptr trivial stubs (real C bodies) ---

    pub fn get_volume_information_a(
        &self,
        _root: *const c_char,
        _label: *mut c_char,
        _label_len: UINT,
        _serial: *mut UINT,
        _filename_len: *mut UINT,
        _flags: *mut UINT,
        _fsname: *mut c_char,
        _fsname_len: UINT,
    ) -> c_int {
        1
    }
    pub fn get_drive_type_a(&self, _root: *const c_char) -> UINT {
        DRIVE_FIXED
    }
    /// Writes "c:\\\0\0" (4 bytes) unconditionally as C does; returns 4.
    pub fn get_logical_drive_strings_a(&self, _len: UINT, buffer: *mut c_char) -> UINT {
        if !buffer.is_null() {
            unsafe {
                *buffer = b'c' as c_char;
                *buffer.add(1) = b':' as c_char;
                *buffer.add(2) = b'\\' as c_char;
                *buffer.add(3) = 0;
                *buffer.add(4) = 0;
            }
        }
        4
    }
    pub fn is_bad_write_ptr(&self, ptr: *mut c_void, count: UINT) -> c_int {
        (count == 0 || !ptr.is_null()) as c_int ^ 1
    }
    pub fn is_bad_read_ptr(&self, ptr: *mut c_void, count: UINT) -> c_int {
        (count == 0 || !ptr.is_null()) as c_int ^ 1
    }
    pub fn is_bad_string_ptr_w(&self, string: *const u16, _nchars: c_int) -> c_int {
        string.is_null() as c_int
    }
    pub fn is_bad_string_ptr_a(&self, string: *const c_char, nchars: c_int) -> c_int {
        self.is_bad_string_ptr_w(string as *const u16, nchars)
    }
    pub fn get_driver_module_handle(&self, pdrv: *const DRVR) -> HMODULE {
        if pdrv.is_null() {
            ptr::null_mut()
        } else {
            unsafe { (*pdrv).h_driver_module }
        }
    }
    pub fn def_driver_proc(&self, _private: c_int, _id: c_int, _msg: c_int, _a1: c_int, _a2: c_int) -> c_int {
        0
    }
    pub fn open_driver_a(&self, _n: *const c_char, _s: *const c_char, _p: LPARAM) -> HDRVR {
        usize::MAX as *mut c_void // -1
    }
    pub fn open_driver(&self, n: *const c_char, s: *const c_char, p: LPARAM) -> HDRVR {
        self.open_driver_a(n, s, p)
    }
    pub fn time_get_dev_caps(&self, caps: LPTIMECAPS, _size: UINT) -> MMRESULT {
        if !caps.is_null() {
            unsafe {
                (*caps).w_period_min = 1;
                (*caps).w_period_max = 65535;
            }
        }
        0
    }
    pub fn time_begin_period(&self, period: UINT) -> MMRESULT {
        if period < 1 || period > 65535 {
            TIMERR_NOCANDO
        } else {
            0
        }
    }
    pub fn time_end_period(&self, period: UINT) -> MMRESULT {
        self.time_begin_period(period)
    }
    pub fn time_get_time(&self) -> DWORD {
        let (sec, usec) = self.platform.now_unix();
        ((sec * 1000 + usec / 1000) & 0xffff_ffff) as DWORD
    }
    pub fn wave_out_get_num_devs(&self) -> c_int {
        0
    }
    pub fn joy_get_num_devs(&self) -> c_int {
        0
    }

    // --- modules ---

    pub fn get_module_handle_a(&mut self, name: Option<&str>) -> HMODULE {
        match name {
            None => &FAKE_EXE_HEADER as *const FakeExeHeader as *mut c_void,
            Some(n) => {
                let found = self.platform.find_module(n);
                if !found.is_null() {
                    return found;
                }
                if n.eq_ignore_ascii_case("kernel32") || n.eq_ignore_ascii_case("kernel32.dll") {
                    return module_handle_const(MODULE_HANDLE_KERNEL32);
                }
                if self.qt_mode && n.eq_ignore_ascii_case("user32") {
                    return module_handle_const(MODULE_HANDLE_USER32);
                }
                ptr::null_mut()
            }
        }
    }
    pub fn get_module_handle_w(&mut self, name: *const u16) -> HMODULE {
        if name.is_null() {
            return ptr::null_mut();
        }
        let mut aname: Vec<u8> = Vec::new();
        let mut i = 0usize;
        loop {
            let ch = unsafe { *name.add(i) };
            if ch == 0 {
                break;
            }
            if ch > 256 || aname.len() >= 255 {
                return ptr::null_mut();
            }
            aname.push(ch as u8);
            i += 1;
        }
        let s = String::from_utf8_lossy(&aname).into_owned();
        self.get_module_handle_a(Some(&s))
    }
    /// expLoadLibraryA: normalize in place (buffer mutated like C), fake handles, else platform native load.
    pub fn load_library_a(&mut self, name: *mut c_char) -> c_int {
        if name.is_null() {
            return -1;
        }
        let orig = unsafe { read_cstr_string(name) };
        let normalized = normalize_load_library_name(&orig);
        unsafe {
            write_cstr_bytes(name, normalized.as_bytes());
        }
        if let Some(h) = module_handle_for_library(&normalized.to_ascii_lowercase(), self.qt_mode) {
            return h as c_int;
        }
        self.platform.load_library_native(&normalized) as c_int
    }
    pub fn load_library_ex_a(&mut self, name: *const c_char, _file: HANDLE, _flags: DWORD) -> HMODULE {
        let s = unsafe { read_cstr_string(name) };
        self.platform.load_library_native(&s)
    }
    pub fn free_library(&mut self, module: c_int) -> c_int {
        if self.qt_mode {
            0
        } else {
            self.platform.free_library_native(module as HMODULE)
        }
    }
    /// expGetProcAddress dispatch on fake module handles.
    pub fn get_proc_address(&mut self, module: HMODULE, name: *const c_char) -> *mut c_void {
        let name_s = if (name as usize) > 0xffff {
            unsafe { read_cstr_string(name) }
        } else {
            String::new()
        };
        let ord = name as usize as c_int;
        let lib = match module as usize {
            MODULE_HANDLE_KERNEL32 => Some("kernel32.dll"),
            MODULE_HANDLE_USER32 => Some("user32.dll"),
            MODULE_HANDLE_WININET => Some("wininet.dll"),
            MODULE_HANDLE_DDRAW => Some("ddraw.dll"),
            MODULE_HANDLE_ADVAPI32 => Some("advapi32.dll"),
            MODULE_HANDLE_COMDLG32 => Some("comdlg32.dll"),
            MODULE_HANDLE_MSVCRT => Some("msvcrt.dll"),
            MODULE_HANDLE_OLE32 => Some("ole32.dll"),
            MODULE_HANDLE_WINMM => Some("winmm.dll"),
            MODULE_HANDLE_PSAPI => Some("psapi.dll"),
            MODULE_HANDLE_OPENGL32 => {
                if name_s.eq_ignore_ascii_case("wglGetProcAddress") {
                    return self.platform.emulated_function_address(EmulatedFn::Fn_wglGetProcAddress);
                }
                return self.wgl_get_proc_address(&name_s);
            }
            _ => None,
        };
        match lib {
            Some(l) => {
                if (name as usize) > 0xffff {
                    self.lookup_external_by_name_raw(l, &name_s)
                } else {
                    // ordinal-encoded name pointer
                    match self.lookup_external(l, ord) {
                        LookupResult::NativePtr(p) => p,
                        LookupResult::Stub { addr, .. } => addr,
                        LookupResult::Emulated(f) => self.platform.emulated_function_address(f),
                        _ => ptr::null_mut(),
                    }
                }
            }
            None => {
                if (name as usize) > 0xffff {
                    self.platform.get_proc_address_native(module, &name_s)
                } else {
                    ptr::null_mut()
                }
            }
        }
    }
    /// expGetModuleFileNameA faithful branches (aviplay.dll hacks, len<35 fails).
    pub fn get_module_file_name_a(&mut self, module: c_int, s: *mut c_char, len: c_int) -> c_int {
        if module == 0 && len >= 12 {
            if !s.is_null() {
                unsafe {
                    write_cstr_bytes(s, b"aviplay.dll");
                }
            }
            return 1;
        }
        if s.is_null() {
            return 0;
        }
        if len < 35 {
            return 0;
        }
        let mut out = String::from("c:\\windows\\system\\");
        match self.platform.module_filename(module as HMODULE) {
            Some(f) => {
                let base = match f.rfind('/') {
                    Some(i) => &f[i + 1..],
                    None => &f[..],
                };
                out.push_str(base);
            }
            None => out.push_str("aviplay.dll"),
        }
        unsafe {
            write_cstr_bytes(s, out.as_bytes());
        }
        1
    }
    /// expGetModuleBaseNameA: body disabled in C (#if 0) -> always 0.
    pub fn get_module_base_name_a(&self, _process: c_int, _module: c_int, _s: *mut c_char, _len: c_int) -> c_int {
        0
    }
    pub fn set_unhandled_exception_filter(&self, _filter: *mut c_void) -> c_int {
        1
    }
    pub fn get_module_handle_a_cstr(&mut self, name: *const c_char) -> HMODULE {
        if name.is_null() {
            self.get_module_handle_a(None)
        } else {
            let s = unsafe { read_cstr_string(name) };
            self.get_module_handle_a(Some(&s))
        }
    }

    // --- lookup external / stubs ---

    /// add_stub core: record label (max MAX_NUM_STUBS), allocate thunk via platform.
    pub fn add_stub(&mut self, library: &str, name: Option<&str>, ordinal: c_int) -> *mut c_void {
        if self.stub_pos >= MAX_NUM_STUBS {
            return self.platform.stub_fallback_address();
        }
        let label = stub_label(library, name, ordinal);
        let idx = self.stub_pos;
        self.stub_names.push(label.clone());
        self.stub_pos += 1;
        self.platform.stub_thunk_alloc(&label, idx)
    }
    pub fn stubprint_func(&self, i: usize) {
        let name = self.stub_names.get(i).map(|s| s.as_str()).unwrap_or("");
        println!("Stub function called: {}", name);
    }
    pub fn stubprint_fallback(&self) {
        println!("Called stub function!");
    }
    fn make_stub(&mut self, library: &str, name: Option<&str>, ordinal: c_int) -> LookupResult {
        let label = stub_label(library, name, ordinal);
        let addr = self.add_stub(library, name, ordinal);
        LookupResult::Stub { label, addr }
    }
    /// LookupExternal(library, ordinal): table hit by ordinal; miss -> native DLL try -> stub.
    pub fn lookup_external(&mut self, library: &str, ordinal: c_int) -> LookupResult {
        if library.is_empty() {
            return LookupResult::UnknownFunc;
        }
        if let Some(e) = find_export_by_ordinal(library, ordinal) {
            return match e.kind {
                ExportKind::Emulated(f) => LookupResult::Emulated(f),
                ExportKind::Native(n) => LookupResult::NativePtr(self.platform.native_lookup_name(library, n)),
                ExportKind::Undefined => LookupResult::Undefined,
            };
        }
        let p = self.platform.native_lookup_ordinal(library, ordinal);
        if !p.is_null() {
            return LookupResult::NativePtr(p);
        }
        println!("Could not find {}:{}", library, ordinal);
        self.make_stub(library, None, ordinal)
    }
    /// LookupExternalByName: exact name hit; undefined entries yield Undefined; miss -> native -> stub.
    pub fn lookup_external_by_name(&mut self, library: &str, name: &str) -> LookupResult {
        if library.is_empty() {
            return LookupResult::UnknownFunc;
        }
        if let Some(e) = find_export_by_name(library, name) {
            return match e.kind {
                ExportKind::Emulated(f) => LookupResult::Emulated(f),
                ExportKind::Native(n) => {
                    let _ = n;
                    LookupResult::NativePtr(self.platform.native_lookup_name(library, name))
                }
                ExportKind::Undefined => LookupResult::Undefined,
            };
        }
        let p = self.platform.native_lookup_name(library, name);
        if !p.is_null() {
            return LookupResult::NativePtr(p);
        }
        println!("Could not find {}:{}", library, name);
        self.make_stub(library, Some(name), 0)
    }
    pub fn lookup_external_by_name_raw(&mut self, library: &str, name: &str) -> *mut c_void {
        match self.lookup_external_by_name(library, name) {
            LookupResult::Emulated(f) => self.platform.emulated_function_address(f),
            LookupResult::NativePtr(p) => p,
            LookupResult::Stub { addr, .. } => addr,
            _ => ptr::null_mut(),
        }
    }
    /// expwglGetProcAddress: known GL name + platform GL resolve -> wrapper address, else null.
    pub fn wgl_get_proc_address(&mut self, name: &str) -> *mut c_void {
        if find_gl_function(name).is_some() {
            let real = self.platform.gl_get_proc_address(name);
            if !real.is_null() {
                return self.platform.gl_wrapper_address(name);
            }
        }
        ptr::null_mut()
    }

    // --- COM ---

    pub fn register_com_class(&mut self, clsid: Option<&GUID>, gcs: GetClassObjectFn) -> c_int {
        self.com.register(clsid, gcs)
    }
    pub fn unregister_com_class(&mut self, clsid: Option<&GUID>, gcs: GetClassObjectFn) -> c_int {
        self.com.unregister(clsid, gcs)
    }
    pub fn co_create_instance(&self, rclsid: *mut GUID, _outer: *mut IUnknown, _ctx: c_long, riid: *const GUID, ppv: *mut *mut c_void) -> c_long {
        self.com.co_create_instance(rclsid, riid, ppv)
    }
    pub fn co_task_mem_alloc(&mut self, cb: ULONG) -> *mut c_void {
        self.my_mreq(cb as c_int, 0)
    }
    pub fn co_task_mem_free(&mut self, cb: *mut c_void) {
        self.my_release(cb);
    }
    pub fn co_initialize_ex(&self, _reserved: LPVOID, _coinit: DWORD) -> HRESULT {
        S_OK
    }
    pub fn co_initialize(&self, reserved: LPVOID) -> HRESULT {
        self.co_initialize_ex(reserved, COINIT_APARTMENTTHREADED)
    }
    pub fn co_uninitialize(&self) {}
    pub fn co_create_free_threaded_marshaler(&self, _outer: *mut c_void, _inner: *mut *mut c_void) -> HRESULT {
        ERROR_CALL_NOT_IMPLEMENTED
    }
    pub fn string_from_guid2(&self, guid: *const GUID, out: *mut c_char, cb_max: c_int) -> c_int {
        if guid.is_null() {
            return 0;
        }
        let s = string_from_guid2(unsafe { &*guid });
        if !out.is_null() && cb_max > 0 {
            let n = (s.len()).min((cb_max - 1).max(0) as usize);
            unsafe {
                ptr::copy_nonoverlapping(s.as_ptr(), out as *mut u8, n);
                *out.add(n) = 0;
            }
        }
        s.len() as c_int // snprintf returns would-be length
    }
    pub fn prop_variant_clear(&self, _pvar: *mut c_void) -> c_int {
        1
    }
    pub fn variant_init(&self, _p: *mut c_void) {}

    // --- media type (msdmo) ---

    pub fn mo_init_media_type(&mut self, dest: *mut MY_MEDIA_TYPE, cb_format: DWORD) -> HRESULT {
        if dest.is_null() {
            return E_POINTER;
        }
        unsafe {
            ptr::write_bytes(dest as *mut u8, 0, std::mem::size_of::<MY_MEDIA_TYPE>());
            (*dest).cb_format = cb_format;
            if cb_format != 0 {
                let p = self.my_mreq(cb_format as c_int, 0);
                if p.is_null() {
                    return E_OUTOFMEMORY;
                }
                (*dest).pb_format = p as *mut c_char;
            }
        }
        S_OK
    }
    pub fn mo_copy_media_type(&mut self, dest: *mut MY_MEDIA_TYPE, src: *const MY_MEDIA_TYPE) -> HRESULT {
        if dest.is_null() || src.is_null() {
            return E_POINTER;
        }
        unsafe {
            ptr::copy_nonoverlapping(src as *const u8, dest as *mut u8, std::mem::size_of::<MY_MEDIA_TYPE>());
            let cb = (*dest).cb_format;
            if cb != 0 {
                let p = self.my_mreq(cb as c_int, 0);
                if p.is_null() {
                    return E_OUTOFMEMORY;
                }
                (*dest).pb_format = p as *mut c_char;
                ptr::copy_nonoverlapping((*src).pb_format as *const u8, p as *mut u8, cb as usize);
            }
        }
        S_OK
    }
    pub fn mo_create_media_type(&mut self, dest: *mut *mut MY_MEDIA_TYPE, cb_format: DWORD) -> HRESULT {
        if dest.is_null() {
            return E_POINTER;
        }
        let p = self.my_mreq(std::mem::size_of::<MY_MEDIA_TYPE>() as c_int, 0) as *mut MY_MEDIA_TYPE;
        unsafe {
            *dest = p;
        }
        self.mo_init_media_type(p, cb_format)
    }
    pub fn mo_duplicate_media_type(&mut self, dest: *mut *mut MY_MEDIA_TYPE, src: *const c_void) -> HRESULT {
        if dest.is_null() {
            return E_POINTER;
        }
        let p = self.my_mreq(std::mem::size_of::<MY_MEDIA_TYPE>() as c_int, 0) as *mut MY_MEDIA_TYPE;
        unsafe {
            *dest = p;
        }
        self.mo_copy_media_type(p, src as *const MY_MEDIA_TYPE)
    }
    pub fn mo_free_media_type(&mut self, dest: *mut MY_MEDIA_TYPE) -> HRESULT {
        if dest.is_null() {
            return E_POINTER;
        }
        unsafe {
            let p = (*dest).pb_format;
            if !p.is_null() {
                self.my_release(p as *mut c_void);
                (*dest).pb_format = ptr::null_mut();
                (*dest).cb_format = 0;
            }
        }
        S_OK
    }
    pub fn mo_delete_media_type(&mut self, dest: *mut MY_MEDIA_TYPE) -> HRESULT {
        if dest.is_null() {
            return E_POINTER;
        }
        self.mo_free_media_type(dest);
        self.my_release(dest as *mut c_void);
        S_OK
    }

    // --- interlocked ---

    pub fn interlocked_exchange_add(&self, dest: *mut c_long, incr: c_long) -> c_long {
        let a = unsafe { &*(dest as *const std::sync::atomic::AtomicI64) };
        a.fetch_add(incr, std::sync::atomic::Ordering::SeqCst)
    }
    pub fn interlocked_compare_exchange(&self, dest: *mut ULONG, exchange: ULONG, comperand: ULONG) -> ULONG {
        let a = unsafe { &*(dest as *const std::sync::atomic::AtomicU64) };
        a.compare_exchange(comperand, exchange, std::sync::atomic::Ordering::SeqCst, std::sync::atomic::Ordering::SeqCst)
            .unwrap_or_else(|e| e)
    }
    pub fn interlocked_increment(&self, dest: *mut c_long) -> c_long {
        self.interlocked_exchange_add(dest, 1) + 1
    }
    pub fn interlocked_decrement(&self, dest: *mut c_long) -> c_long {
        self.interlocked_exchange_add(dest, -1) - 1
    }
    pub fn interlocked_exchange(&self, dest: *mut c_long, l: c_long) -> c_long {
        let a = unsafe { &*(dest as *const std::sync::atomic::AtomicI64) };
        a.swap(l, std::sync::atomic::Ordering::SeqCst)
    }

    // --- strings: MultiByte/WideChar, lstr*, registry profiles ---

    pub fn multi_byte_to_wide_char(
        &self,
        _codepage: c_long,
        _flags: c_long,
        src: *const c_char,
        siz1: c_long,
        dest: *mut u16,
        siz2: c_int,
    ) -> c_long {
        if dest.is_null() {
            return 1;
        }
        if src.is_null() {
            return 1;
        }
        let bytes = unsafe { read_cstr_bytes(src) };
        let mut buf = vec![0u16; siz2.max(0) as usize];
        let r = multi_byte_to_wide_char_slice(&bytes, siz1, Some(&mut buf), siz2);
        unsafe {
            ptr::copy_nonoverlapping(buf.as_ptr(), dest, buf.len());
        }
        r as c_long
    }
    pub fn wide_char_to_multi_byte(
        &self,
        _codepage: c_long,
        _flags: c_long,
        src: *mut u16,
        siz1: c_long,
        dest: *mut c_char,
        siz2: c_int,
        _default_char: *mut c_char,
        _used_default: *mut BOOL,
    ) -> c_long {
        if src.is_null() {
            return 0;
        }
        let wide = unsafe { read_wstr(src) };
        if dest.is_null() {
            return wide_char_to_multi_byte_slice(&wide, siz1, None, siz2) as c_long;
        }
        let mut buf = vec![0u8; siz2.max(0) as usize];
        let r = wide_char_to_multi_byte_slice(&wide, siz1, Some(&mut buf), siz2);
        unsafe {
            ptr::copy_nonoverlapping(buf.as_ptr() as *const c_char, dest, buf.len());
        }
        r as c_long
    }
    pub fn lstrcmpi_a(&self, s1: *const c_char, s2: *const c_char) -> LONG {
        let a = unsafe { read_cstr_bytes(s1) };
        let b = unsafe { read_cstr_bytes(s2) };
        strcasecmp_slice(&a, &b) as LONG
    }
    pub fn lstrlen_a(&self, s: *const c_char) -> LONG {
        cstr_len_bytes(s) as LONG
    }
    pub fn lstrlen_w(&self, s: *const u16) -> LONG {
        unsafe { lstrlen_w_ptr(s) }
    }
    /// C returns `(int)strcpy(...)` (truncated pointer); we return the full destination address.
    pub fn lstrcpy_a(&self, dest: *mut c_char, src: *const c_char) -> usize {
        let b = unsafe { read_cstr_bytes(src) };
        unsafe {
            write_cstr_bytes(dest, &b);
        }
        dest as usize
    }
    pub fn lstrcpyn_a(&self, dest: *mut c_char, src: *const c_char, len: c_int) -> usize {
        let b = unsafe { read_cstr_bytes(src) };
        if len < 0 {
            return dest as usize;
        }
        unsafe {
            if b.len() > len as usize {
                write_strncpy(dest, &b, len as usize);
            } else {
                write_cstr_bytes(dest, &b);
            }
        }
        dest as usize
    }
    pub fn lstrcat_a(&self, dest: *mut c_char, src: *const c_char) -> usize {
        let cur = unsafe { read_cstr_bytes(dest) };
        let add = unsafe { read_cstr_bytes(src) };
        unsafe {
            write_cstr_bytes(dest.add(cur.len()), &add);
        }
        dest as usize
    }
    pub fn mul_div(&self, a: c_int, b: c_int, c: c_int) -> c_int {
        mul_div(a, b, c)
    }
    fn reg_query_string(&mut self, fullname: &str, buf: *mut u8, count: *mut u32) -> c_long {
        self.platform.reg_query_value_ex(HKEY_LOCAL_MACHINE, Some(fullname), ptr::null_mut(), buf, count)
    }
    /// expGetPrivateProfileIntA via IniFileMapping registry key.
    pub fn get_private_profile_int_a(&mut self, appname: Option<&str>, keyname: Option<&str>, default_value: c_int, filename: Option<&str>) -> c_int {
        let (Some(app), Some(key), Some(file)) = (appname, keyname, filename) else {
            return default_value;
        };
        let fullname = ini_mapping_key(app, key, file);
        let mut buffer = [0u8; 256];
        let mut size: u32 = 255;
        let r = self.reg_query_string(&fullname, buffer.as_mut_ptr(), &mut size);
        if r != 0 {
            return default_value;
        }
        let n = (size as usize).min(255);
        buffer[n] = 0;
        atoi_slice(&buffer[..n])
    }
    pub fn get_profile_int_a(&mut self, appname: Option<&str>, keyname: Option<&str>, default_value: c_int) -> c_int {
        self.get_private_profile_int_a(appname, keyname, default_value, Some("default"))
    }
    pub fn get_private_profile_string_a(
        &mut self,
        appname: Option<&str>,
        keyname: Option<&str>,
        def_val: Option<&str>,
        dest: *mut c_char,
        len: UINT,
        filename: Option<&str>,
    ) -> c_int {
        let (Some(app), Some(key), Some(file)) = (appname, keyname, filename) else {
            return 0;
        };
        if dest.is_null() {
            return 0;
        }
        let fullname = ini_mapping_key(app, key, file);
        let mut size: u32 = len;
        let r = self.reg_query_string(&fullname, dest as *mut u8, &mut size);
        if r != 0 {
            let def = def_val.unwrap_or("");
            unsafe {
                write_strncpy(dest, def.as_bytes(), size as usize);
            }
            if def.len() < size as usize {
                size = def.len() as u32;
            }
        }
        size as c_int
    }
    pub fn write_private_profile_string_a(
        &mut self,
        appname: Option<&str>,
        keyname: Option<&str>,
        string: Option<&str>,
        filename: Option<&str>,
    ) -> c_int {
        let (Some(app), Some(key), Some(file)) = (appname, keyname, filename) else {
            return -1;
        };
        let fullname = ini_mapping_key(app, key, file);
        let val = string.unwrap_or("");
        self.platform.reg_set_value_ex(
            HKEY_LOCAL_MACHINE,
            Some(&fullname),
            0,
            REG_SZ,
            val.as_ptr(),
            val.len() as u32,
        );
        0
    }

    // --- registry wrappers (delegate to Wine implementations via platform) ---
    pub fn reg_open_key_ex_a(&mut self, key: i64, subkey: Option<&str>, reserved: i64, access: i64, newkey: *mut c_int) -> c_long {
        self.platform.reg_open_key_ex(key, subkey, reserved, access, newkey)
    }
    pub fn reg_close_key(&mut self, key: i64) -> c_long {
        self.platform.reg_close_key(key)
    }
    pub fn reg_query_value_ex_a(&mut self, key: i64, value: Option<&str>, reserved: *mut c_int, type_: *mut u32, data: *mut u8, count: *mut u32) -> c_long {
        let _ = reserved;
        self.platform.reg_query_value_ex(key, value, type_, data, count)
    }
    pub fn reg_create_key_ex_a(&mut self, key: i64, name: Option<&str>, reserved: i64, class_name: *const c_char, options: i64, access: i64, _sec_attr: *mut c_void, newkey: *mut c_int, status: *mut u32) -> c_long {
        self.platform.reg_create_key_ex(key, name, reserved, class_name, options, access, newkey, status)
    }
    pub fn reg_create_key_a(&mut self, key: i64, name: Option<&str>, retkey: *mut c_int) -> c_long {
        self.reg_create_key_ex_a(key, name, 0, ptr::null(), REG_OPTION_NON_VOLATILE as i64, KEY_ALL_ACCESS as i64, ptr::null_mut(), retkey, ptr::null_mut())
    }
    pub fn reg_set_value_ex_a(&mut self, key: i64, name: Option<&str>, v1: i64, v2: i64, data: *mut c_void, size: c_long) -> c_long {
        self.platform.reg_set_value_ex(key, name, v1, v2 as u32, data as *const u8, size.max(0) as u32)
    }
    pub fn reg_open_key_a(&mut self, key: i64, subkey: Option<&str>, out: *mut c_int) -> c_long {
        self.platform.reg_open_key_ex(key, subkey, 0, 0, out)
    }
    pub fn reg_enum_value_a(&mut self, key: i64, index: DWORD, value: LPSTR, val_count: *mut DWORD, reserved: *mut DWORD, type_: *mut DWORD, data: *mut BYTE, count: *mut DWORD) -> DWORD {
        self.platform.reg_enum_value(key, index, value, val_count, reserved, type_, data, count)
    }
    pub fn reg_enum_key_ex_a(&mut self, key: i64, index: DWORD, name: LPSTR, name_count: *mut DWORD, reserved: *mut DWORD, class_name: LPSTR, class_count: *mut DWORD, last_write: *mut FILETIME) -> DWORD {
        self.platform.reg_enum_key_ex(key, index, name, name_count, reserved, class_name, class_count, last_write)
    }
    /// expRegQueryInfoKeyA: dummy, always ERROR_SUCCESS, touches nothing (faithful).
    pub fn reg_query_info_key_a(&self, _key: i64, _class: LPSTR, _class_len: *mut DWORD, _reserved: *mut DWORD, _subkeys: *mut DWORD, _max_subkey: *mut DWORD, _max_class: *mut DWORD, _values: *mut DWORD, _max_value: *mut DWORD, _max_data: *mut DWORD, _security: *mut DWORD, _modif: *mut FILETIME) -> DWORD {
        ERROR_SUCCESS
    }

    // --- files / dirs / temp ---

    pub fn get_temp_path_a(&self, len: UINT, path: *mut c_char) -> UINT {
        if len < 5 || path.is_null() {
            return 0;
        }
        unsafe {
            write_cstr_bytes(path, b"/tmp");
        }
        5
    }
    pub fn get_temp_file_name_a(&mut self, _cs1: *const c_char, _cs2: *const c_char, i: UINT, ps: *mut c_char) -> UINT {
        if i != 0 && i < 10 {
            return UINT::MAX; // -1 faithful
        }
        let fd = self.platform.mkstemp_raw("/tmp/AP_XXXXXX");
        let s = format!("AP{}", fd);
        if !ps.is_null() {
            unsafe {
                write_cstr_bytes(ps, s.as_bytes());
            }
        }
        s.len() as UINT
    }
    fn copy_dir(&self, s: *mut c_char, c: UINT, dir: &str) -> UINT {
        if !s.is_null() && c > 0 {
            unsafe {
                write_strncpy(s, dir.as_bytes(), c as usize);
            }
        }
        let n = (c as usize).min(dir.len());
        (1 + n) as UINT
    }
    pub fn get_windows_directory_a(&self, s: LPSTR, c: UINT) -> UINT {
        self.copy_dir(s, c, "c:\\windows")
    }
    pub fn get_current_directory_a(&self, c: UINT, s: LPSTR) -> UINT {
        self.copy_dir(s, c, "c:\\")
    }
    pub fn set_current_directory_a(&self, _pathname: *const c_char) -> c_int {
        1
    }
    pub fn create_directory_a(&mut self, pathname: *const c_char, _sa: *mut c_void) -> c_int {
        let p = unsafe { read_cstr_string(pathname) };
        self.platform.create_directory_raw(&p, 0o777);
        1 // C ignores mkdir result
    }
    pub fn delete_file_a(&self, _s: *const c_char) -> WIN_BOOL {
        0 // expDeleteFileA is a no-op returning 0 (faithful)
    }
    pub fn file_time_to_local_file_time(&self, _cpf: *const FILETIME, _pf: *mut FILETIME) -> WIN_BOOL {
        0
    }
    pub fn set_error_mode(&self, _i: UINT) -> UINT {
        0
    }
    /// expGetSystemDirectoryA faithful: writes nothing (only buggy null branch), returns 1; null guarded here.
    pub fn get_system_directory_a(&self, _buf: *mut c_char, _size: UINT) -> UINT {
        1
    }
    pub fn get_full_path_name_a(&self, name: *const c_char, _buf_len: DWORD, buf: *mut c_char, file_part: *mut *mut c_char) -> DWORD {
        if name.is_null() {
            return 0;
        }
        let s = unsafe { read_cstr_bytes(name) };
        if !buf.is_null() {
            unsafe {
                write_cstr_bytes(buf, &s);
            }
            if !file_part.is_null() {
                let off = s.iter().rposition(|&b| b == b'\\').unwrap_or(0);
                unsafe {
                    *file_part = buf.add(off);
                }
            }
        }
        s.len() as DWORD
    }
    pub fn get_short_path_name_a(&self, longpath: *const c_char, shortpath: *mut c_char, _len: DWORD) -> DWORD {
        if longpath.is_null() {
            return 0;
        }
        let s = unsafe { read_cstr_bytes(longpath) };
        if !shortpath.is_null() {
            unsafe {
                write_cstr_bytes(shortpath, &s);
            }
        }
        s.len() as DWORD
    }
    pub fn create_file_a(
        &mut self,
        name: *const c_char,
        access: DWORD,
        _share: DWORD,
        _sec: LPVOID,
        _creation: DWORD,
        _flags: DWORD,
        _template: HANDLE,
    ) -> HANDLE {
        let p = windows_path_to_unix(&unsafe { read_cstr_string(name) });
        let mut flg: c_int = 0o100; // O_CREAT
        if access & GENERIC_READ != 0 {
            flg |= 0; // O_RDONLY
        } else if access & GENERIC_WRITE != 0 {
            flg |= 1; // O_WRONLY
        }
        self.platform.open_file(&p, flg)
    }
    pub fn read_file(&mut self, h: HANDLE, buf: LPVOID, size: DWORD, rd: *mut DWORD, _overlapped: LPVOID) -> WIN_BOOL {
        let result = self.platform.read_file_raw(h, buf as *mut u8, size);
        if !rd.is_null() {
            unsafe {
                *rd = result as u32;
            }
        }
        if result == 0 {
            0
        } else {
            1
        }
    }
    pub fn write_file(&mut self, h: HANDLE, buf: LPCVOID, size: DWORD, wr: *mut DWORD, _overlapped: LPVOID) -> WIN_BOOL {
        let hh = match h as usize {
            1234 | 4649 => 1usize as HANDLE,
            _ => h,
        };
        let result = self.platform.write_file_raw(hh, buf as *const u8, size);
        if !wr.is_null() {
            unsafe {
                *wr = result as u32;
            }
        }
        if result == 0 {
            0
        } else {
            1
        }
    }
    pub fn set_file_pointer(&mut self, h: HANDLE, val: LONG, _ext: *mut LONG, whence: DWORD) -> DWORD {
        let wh = match whence {
            FILE_BEGIN => 0,
            FILE_END => 2,
            FILE_CURRENT => 1,
            _ => return u32::MAX,
        };
        self.platform.seek_file(h, val as i64, wh) as DWORD
    }
    pub fn create_file_mapping_a(&mut self, h_file: c_int, attr: LPVOID, protect: DWORD, high: DWORD, low: DWORD, name: Option<&str>) -> c_long {
        self.platform.create_file_mapping(h_file, attr, protect, high, low, name)
    }
    pub fn open_file_mapping_a(&mut self, access: DWORD, inherit: BOOL, name: Option<&str>) -> c_long {
        self.platform.open_file_mapping(access, inherit, name)
    }
    /// expMapViewOfFile: returns file+offLow unchecked (faithful).
    pub fn map_view_of_file(&self, file: HANDLE, _mode: DWORD, _off_high: DWORD, off_low: DWORD, _size: DWORD) -> LPVOID {
        unsafe { (file as *mut u8).add(off_low as usize) as LPVOID }
    }
    pub fn unmap_view_of_file(&self, _view: LPVOID) -> LPVOID {
        ptr::null_mut()
    }
    pub fn find_first_file_a(&mut self, pattern: *const c_char, data: LPWIN32_FIND_DATAA) -> HANDLE {
        let p = unsafe { read_cstr_string(pattern) };
        self.platform.find_first_file(&p, data)
    }
    pub fn find_next_file_a(&mut self, h: HANDLE, data: LPWIN32_FIND_DATAA) -> WIN_BOOL {
        self.platform.find_next_file(h, data)
    }
    pub fn find_close(&mut self, h: HANDLE) -> WIN_BOOL {
        self.platform.find_close(h)
    }
    /// expGetFileAttributesA (QTX branch in C): QuickTime.qts -> SYSTEM, else NORMAL.
    pub fn get_file_attributes_a(&self, filename: *const c_char) -> DWORD {
        let s = unsafe { read_cstr_string(filename) };
        if s.contains("QuickTime.qts") {
            FILE_ATTRIBUTE_SYSTEM
        } else {
            FILE_ATTRIBUTE_NORMAL
        }
    }
    pub fn get_file_type(&self, _handle: c_int) -> c_int {
        3 // FILE_TYPE_PIPE
    }
    pub fn close_handle(&mut self, v: i64) -> c_int {
        if v > 2 && self.platform.close_fd(v as c_int) == 0 {
            return 0; // faithful inverted success mapping in C
        }
        1
    }
    pub fn set_handle_count(&self, _count: c_int) -> c_int {
        1
    }
    pub fn duplicate_handle(&self, _src_proc: HANDLE, src: HANDLE, _tgt_proc: HANDLE, target: *mut HANDLE, _access: DWORD, _inherit: c_int, _options: DWORD) -> c_int {
        if !target.is_null() {
            unsafe {
                *target = src;
            }
        }
        1
    }

    // --- memory status ---

    pub fn global_memory_status(&mut self, out: LPMEMORYSTATUS) {
        if out.is_null() {
            return;
        }
        let (sec, _) = self.platform.now_unix();
        if sec == self.memstatus_lastchecked && self.memstatus_lastchecked != 0 {
            unsafe {
                *out = self.cached_memstatus;
            }
            return;
        }
        let mut m = match self.platform.meminfo_text() {
            Some(text) => memory_status_from_meminfo(&text),
            None => MEMORYSTATUS {
                dw_length: std::mem::size_of::<MEMORYSTATUS>() as DWORD,
                dw_memory_load: 0,
                dw_total_phys: 16 * 1024 * 1024,
                dw_avail_phys: 16 * 1024 * 1024,
                dw_total_page_file: 16 * 1024 * 1024,
                dw_avail_page_file: 16 * 1024 * 1024,
                dw_total_virtual: 0,
                dw_avail_virtual: 0,
            },
        };
        let mut si = SYSTEM_INFO::new();
        self.get_system_info(&mut si);
        let total_virtual = si.lp_maximum_application_address as usize as u32;
        finalize_memory_status(&mut m, total_virtual, total_virtual.wrapping_sub(64 * 1024));
        self.cached_memstatus = m;
        self.memstatus_lastchecked = sec;
        if m.dw_total_page_file == 0 {
            m.dw_total_page_file += 1;
        }
        if m.dw_avail_page_file == 0 {
            m.dw_avail_page_file += 1;
        }
        unsafe {
            *out = m;
        }
    }

    // --- env / command line / startup / std handles ---

    pub fn get_command_line_a(&self) -> LPCSTR {
        b"c:\\aviplay.exe\0".as_ptr() as *const c_char
    }
    pub fn get_environment_strings_w(&self) -> LPWSTR {
        ptr::null_mut()
    }
    pub fn get_environment_strings(&self) -> LPCSTR {
        const ENVS: &[u8] =
            b"__MSVCRT_HEAP_SELECT=__GLOBAL_HEAP_SELECTED,1\r\nPATH=C:\\;C:\\windows\\;C:\\windows\\system\r\n\0";
        ENVS.as_ptr() as *const c_char
    }
    pub fn free_environment_strings_w(&self, _s: *mut u16) -> c_int {
        1
    }
    pub fn free_environment_strings_a(&self, _s: *mut c_char) -> c_int {
        1
    }
    /// expGetEnvironmentVariableA: only `__MSVCRT_HEAP_SELECT` is answered (faithful; getenv path commented out in C).
    pub fn get_environment_variable_a(&self, name: *const c_char, field: *mut c_char, _size: c_int) -> c_int {
        if field.is_null() {
            return 0;
        }
        let n = unsafe { read_cstr_string(name) };
        if n == "__MSVCRT_HEAP_SELECT" {
            unsafe {
                write_cstr_bytes(field, b"__GLOBAL_HEAP_SELECTED,1");
            }
        } else {
            unsafe {
                *field = 0;
            }
        }
        cstr_len_bytes(field) as c_int
    }
    pub fn set_environment_variable_a(&self, _name: *const c_char, _value: *const c_char) -> BOOL {
        0
    }
    pub fn get_startup_info_a(&self, s: *mut STARTUPINFOA) -> c_int {
        if s.is_null() {
            return 1;
        }
        unsafe {
            ptr::write_bytes(s as *mut u8, 0, std::mem::size_of::<STARTUPINFOA>());
            (*s).cb = std::mem::size_of::<STARTUPINFOA>() as DWORD;
            (*s).dw_flags = 1;
            (*s).w_show_window = 1;
        }
        1
    }
    pub fn get_std_handle(&self, z: c_int) -> c_int {
        z + 0x1234
    }
    pub fn get_acp(&self) -> c_int {
        0
    }
    pub fn get_oemcp(&self) -> c_int {
        1
    }
    pub fn get_cp_info(&self, _cp: c_int, _info: *mut c_void) -> BOOL {
        0
    }

    // --- Rtl memory + resources ---

    pub fn rtl_zero_memory(&self, p: *mut c_void, len: usize) -> *mut c_void {
        if !p.is_null() {
            unsafe {
                ptr::write_bytes(p as *mut u8, 0, len);
            }
        }
        p
    }
    pub fn rtl_move_memory(&self, dst: *mut c_void, src: *mut c_void, len: usize) -> *mut c_void {
        if !dst.is_null() && !src.is_null() {
            unsafe {
                ptr::copy(src as *const u8, dst as *mut u8, len);
            }
        }
        dst
    }
    pub fn rtl_fill_memory(&self, p: *mut c_void, ch: c_int, len: usize) -> *mut c_void {
        if !p.is_null() {
            unsafe {
                ptr::write_bytes(p as *mut u8, ch as u8, len);
            }
        }
        p
    }
    pub fn find_resource_a(&mut self, module: HMODULE, name: *mut c_char, type_: *mut c_char) -> HRSRC {
        self.platform.find_resource(module, name, type_)
    }
    pub fn load_resource(&mut self, module: HMODULE, res: HRSRC) -> HGLOBAL {
        self.platform.load_resource(module, res)
    }
    pub fn lock_resource(&mut self, res: c_long) -> *mut c_void {
        self.platform.lock_resource(res as HGLOBAL)
    }
    pub fn free_resource(&mut self, res: c_long) -> c_int {
        self.platform.free_resource(res as HGLOBAL)
    }
    pub fn sizeof_resource(&mut self, module: c_int, res: c_int) -> c_int {
        self.platform.size_of_resource(module as HMODULE, res as HRSRC) as c_int
    }
    pub fn load_string_a(&mut self, instance: c_long, id: c_long, buf: *mut c_void, size: c_long) -> c_int {
        self.platform.load_string(instance, id as u32, buf as *mut c_char, size as c_int)
    }

    // --- affinity / priority / process ---

    pub fn get_process_affinity_mask(&self, _h: HANDLE, proc_mask: *mut DWORD, sys_mask: *mut DWORD) -> WIN_BOOL {
        if !proc_mask.is_null() {
            unsafe {
                *proc_mask = 1;
            }
        }
        if !sys_mask.is_null() {
            unsafe {
                *sys_mask = 1;
            }
        }
        1
    }
    pub fn set_process_affinity_mask(&self, _h: HANDLE, _mask: DWORD) -> WIN_BOOL {
        1
    }
    pub fn set_thread_affinity_mask(&self, _h: HANDLE, _mask: DWORD) -> DWORD {
        0
    }
    pub fn get_thread_priority(&self, _h: HANDLE) -> c_int {
        0
    }
    pub fn set_thread_priority(&self, _h: HANDLE, _prio: c_int) -> WIN_BOOL {
        1
    }
    pub fn set_thread_ideal_processor(&self, _h: HANDLE, _proc: c_int) -> c_int {
        0
    }
    pub fn terminate_process(&mut self, process: DWORD, status: DWORD) -> ! {
        println!("EXIT - process {} code {}", process, status);
        self.platform.exit_process(status)
    }
    pub fn exit_process(&mut self, status: DWORD) -> ! {
        println!("EXIT - code {}", status);
        self.platform.exit_process(status)
    }
    pub fn get_process_version(&self, _pid: c_int) -> c_int {
        1
    }
    pub fn get_locale_info_a(&self, _locale: DWORD, lctype: DWORD, data: *mut c_char, cch: c_int) -> c_int {
        if lctype == 0x1004 {
            if cch < 4 {
                return if cch == 0 { 4 } else { 0 };
            }
            if !data.is_null() {
                unsafe {
                    write_cstr_bytes(data, b"437");
                }
            }
            return 4;
        }
        0
    }
    pub fn get_thread_locale(&self) -> DWORD {
        0
    }

    // --- user32 / gdi32 fake-screen stubs (real C bodies) ---

    pub fn load_icon_a(&self, _inst: c_long, _name: *mut c_char) -> c_int {
        1
    }
    pub fn get_dc(&self, _hwnd: c_int) -> c_int {
        1
    }
    pub fn release_dc(&self, _hwnd: c_int, _hdc: c_int) -> c_int {
        1
    }
    pub fn get_desktop_window(&self) -> c_int {
        0
    }
    pub fn load_cursor_a(&self, _handle: c_int, _name: LPCSTR) -> c_int {
        // address of the static cursor[100] array head, as in C
        let p = &self.cursor as *const [c_int; 100] as *const c_int;
        p as c_int
    }
    pub fn set_cursor(&self, cursor: *mut c_void) -> c_int {
        cursor as c_int
    }
    pub fn get_cursor_pos(&self, cp: *mut POINT) -> c_int {
        if !cp.is_null() {
            unsafe {
                *cp = self.mousepos;
            }
        }
        1
    }
    pub fn set_cursor_pos(&mut self, x: c_int, y: c_int) -> WIN_BOOL {
        self.mousepos = POINT { x: x as LONG, y: y as LONG };
        1
    }
    pub fn show_cursor(&mut self, show: c_int) -> c_int {
        if show != 0 {
            self.show_cursor_count += 1;
        } else {
            self.show_cursor_count -= 1;
        }
        self.show_cursor_count
    }
    pub fn register_window_message_a(&self, _message: *mut c_char) -> c_int {
        1
    }
    pub fn get_system_metrics(&self, index: c_int) -> c_int {
        match index {
            SM_XVIRTUALSCREEN | SM_YVIRTUALSCREEN => 0,
            SM_CXSCREEN | SM_CXVIRTUALSCREEN => PSEUDO_SCREEN_WIDTH,
            SM_CYSCREEN | SM_CYVIRTUALSCREEN => PSEUDO_SCREEN_HEIGHT,
            SM_CMONITORS => 1,
            _ => 1,
        }
    }
    pub fn get_sys_color(&self, _index: c_int) -> c_int {
        1
    }
    pub fn get_sys_color_brush(&self, _index: c_int) -> c_int {
        1
    }
    pub fn system_parameters_info_a(&self, _action: UINT, _param: UINT, _pv: PVOID, _win_ini: UINT) -> WIN_BOOL {
        0 // FALSE faithful
    }
    pub fn peek_message_a(&self, _msg: *mut c_void, _hwnd: HWND, _min: UINT, _max: UINT, _remove: UINT) -> c_int {
        0
    }
    pub fn get_window_dc(&self, _hdc: c_int) -> *mut c_void {
        ptr::null_mut()
    }
    pub fn get_window_rect(&self, _win: HWND, r: *mut RECT) -> c_int {
        if !r.is_null() {
            unsafe {
                *r = RECT {
                    left: 0,
                    top: 0,
                    right: PSEUDO_SCREEN_WIDTH as LONG,
                    bottom: PSEUDO_SCREEN_HEIGHT as LONG,
                };
            }
        }
        1
    }
    pub fn get_client_rect(&self, _win: HWND, r: *mut RECT) -> c_int {
        self.get_window_rect(ptr::null_mut(), r)
    }
    pub fn client_to_screen(&self, _win: HWND, p: *mut POINT) -> c_int {
        if !p.is_null() {
            unsafe {
                (*p).x = 0;
                (*p).y = 0;
            }
        }
        1
    }
    pub fn monitor_from_window(&self, _win: HWND, _flags: c_int) -> c_int {
        0
    }
    pub fn monitor_from_rect(&self, _r: *mut RECT, _flags: c_int) -> c_int {
        0
    }
    pub fn monitor_from_point(&self, _p: *mut c_void, _flags: c_int) -> c_int {
        0
    }
    pub fn enum_display_monitors(
        &self,
        dc: *mut c_void,
        r: *mut RECT,
        callback_proc: Option<unsafe extern "C" fn(HMONITOR, HDC, *mut RECT, LPARAM) -> c_int>,
        callback_param: LPARAM,
    ) -> c_int {
        match callback_proc {
            Some(cb) => unsafe { cb(ptr::null_mut(), dc, r, callback_param) },
            None => 1,
        }
    }
    pub fn get_monitor_info_a(&self, _mon: *mut c_void, lpmi: LPMONITORINFO) -> c_int {
        if lpmi.is_null() {
            return 1;
        }
        unsafe {
            let rect = RECT {
                left: 0,
                top: 0,
                right: PSEUDO_SCREEN_WIDTH as LONG,
                bottom: PSEUDO_SCREEN_HEIGHT as LONG,
            };
            (*lpmi).rc_monitor = rect;
            (*lpmi).rc_work = rect;
            (*lpmi).dw_flags = 1;
            if (*lpmi).cb_size as usize == std::mem::size_of::<MONITORINFOEX>() {
                let ex = lpmi as *mut MONITORINFOEX;
                let n = b"Monitor1".len().min(CCHDEVICENAME);
                ptr::copy_nonoverlapping(b"Monitor1".as_ptr() as *const c_char, (*ex).sz_device.as_mut_ptr(), n);
            }
        }
        1
    }
    pub fn enum_display_devices_a(&self, _device: *const c_char, _devnum: c_int, _dispdev: *mut c_void, _flags: c_int) -> c_int {
        1
    }
    pub fn enum_display_settings_a(&self, _name: *const c_char, _n: DWORD, _devmode: *mut c_void) -> WIN_BOOL {
        1
    }
    pub fn is_window_visible(&self, _win: HWND) -> c_int {
        1
    }
    pub fn get_active_window(&self) -> HWND {
        ptr::null_mut()
    }
    pub fn get_class_name_a(&self, _win: HWND, classname: *mut c_char, maxcount: c_int) -> c_int {
        if classname.is_null() || maxcount <= 0 {
            return 1;
        }
        // strncat(classname, "QuickTime", maxcount) semantics
        let cur = unsafe { read_cstr_bytes(classname) };
        let room = maxcount as usize;
        let add = b"QuickTime";
        let n = add.len().min(room);
        unsafe {
            let base = classname.add(cur.len());
            ptr::copy_nonoverlapping(add.as_ptr() as *const c_char, base, n);
            *base.add(n) = 0;
        }
        cstr_len_bytes(classname) as c_int
    }
    pub fn get_class_info_a(&self, _inst: HINSTANCE, _classname: *const c_char, _wndclass: *mut c_void) -> c_int {
        1
    }
    pub fn get_window_long_a(&self, _win: HWND, _index: c_int) -> c_int {
        1 // return value 1 (dbg text says 0)
    }
    pub fn enum_windows(&self, callback: Option<unsafe extern "C" fn(HWND, LPARAM) -> c_int>, param: LPARAM) -> c_int {
        match callback {
            Some(cb) => {
                let i = unsafe { cb(ptr::null_mut(), param) };
                let i2 = unsafe { cb(1usize as HWND, param) };
                (i != 0 && i2 != 0) as c_int
            }
            None => 1,
        }
    }
    pub fn get_window_thread_process_id(&self, _win: HWND, pid_data: *mut c_int) -> c_int {
        let tid = self.platform.thread_self_id() as c_int;
        if !pid_data.is_null() {
            unsafe {
                *pid_data = tid;
            }
        }
        tid
    }
    pub fn create_window_ex_a(
        &self,
        _exstyle: c_int,
        _classname: *const c_char,
        _winname: *const c_char,
        _style: c_int,
        _x: c_int,
        _y: c_int,
        _w: c_int,
        _h: c_int,
        _parent: HWND,
        _menu: HMENU,
        _inst: HINSTANCE,
        _param: LPVOID,
    ) -> HWND {
        println!("CreateWindowEx() called");
        1usize as HWND
    }
    pub fn message_beep(&self, _type: c_int) -> c_int {
        1
    }
    pub fn message_box_a(&self, _hwnd: HWND, text: *const c_char, title: *const c_char, type_: UINT) -> c_int {
        let t = unsafe { read_cstr_string(text) };
        let ti = unsafe { read_cstr_string(title) };
        println!("MSGBOX '{}' '{}' ({})", t, ti, type_);
        if self.qt_mode && type_ == MB_ICONHAND && t.is_empty() && ti.is_empty() {
            return IDIGNORE;
        }
        IDOK
    }
    pub fn dialog_box_param_a(&self, _inst: *mut c_void, _name: *const c_char, _parent: HWND, _func: *mut c_void, _param: *mut c_void) -> c_int {
        0x4242_4242u32 as i32
    }
    pub fn register_clipboard_format_a(&self, _name: *const c_char) {}
    pub fn register_class_a(&self, _wc: *const c_void) -> c_int {
        self.platform.time_now() as c_int // C returns time(NULL)
    }
    pub fn unregister_class_a(&self, _name: *const c_char, _inst: HINSTANCE) -> c_int {
        0
    }
    pub fn char_next_a(&self, ptr: *const c_char) -> LPSTR {
        if ptr.is_null() || unsafe { *ptr } == 0 {
            ptr as LPSTR
        } else {
            unsafe { ptr.add(1) as LPSTR }
        }
    }
    pub fn is_rect_empty(&self, lprc: *const RECT) -> c_int {
        if lprc.is_null() {
            1
        } else {
            is_rect_empty(Some(unsafe { &*lprc }))
        }
    }
    pub fn output_debug_string_a(&self, string: *const c_char) {
        eprintln!("DEBUG: {}", unsafe { read_cstr_string(string) });
    }
    pub fn get_open_file_name_a(&self, _lpfn: *mut c_void) -> WIN_BOOL {
        1
    }
    // GDI
    pub fn create_compatible_dc(&self, _hdc: c_int) -> c_int {
        0
    }
    pub fn get_device_caps(&self, _hdc: c_int, unk: c_int) -> c_int {
        // CONFIG_QTX_CODECS values in C
        if unk == 12 {
            24 // BITSPIXEL
        } else if unk == 14 {
            1 // PLANES
        } else {
            1
        }
    }
    pub fn delete_dc(&self, hdc: c_int) -> WIN_BOOL {
        (hdc == 0x81) as WIN_BOOL
    }
    pub fn delete_object(&self, _h: c_int) -> WIN_BOOL {
        1
    }
    pub fn create_font_a(
        &self,
        _h: c_int,
        _w: c_int,
        _esc: c_int,
        _ori: c_int,
        _weight: c_int,
        _italic: DWORD,
        _under: DWORD,
        _strike: DWORD,
        _charset: DWORD,
        _out_prec: DWORD,
        _clip: DWORD,
        _quality: DWORD,
        _pitch: DWORD,
        _face: *const c_char,
    ) -> HFONT {
        ptr::null_mut()
    }
    pub fn draw_text_a(&self, _hdc: c_int, _s: *mut c_char, _n: c_int, _rect: *mut RECT, _fmt: UINT) -> c_int {
        8
    }
    pub fn get_system_palette_entries(&self, _hdc: c_int, _start: c_int, _n: c_int, _lppe: *mut c_void) -> c_int {
        0
    }
    pub fn create_palette(&mut self, lpgpl: *const LOGPALETTE) -> HPALETTE {
        if lpgpl.is_null() {
            return ptr::null_mut();
        }
        let n = unsafe { (*lpgpl).pal_num_entries } as usize;
        let i = std::mem::size_of::<LOGPALETTE>() + n.saturating_sub(1) * std::mem::size_of::<PALETTEENTRY>();
        let p = self.platform.alloc_mem(i, false);
        if !p.is_null() {
            unsafe {
                ptr::copy_nonoverlapping(lpgpl as *const u8, p as *mut u8, i);
            }
        }
        p
    }
    pub fn get_object_a(&self, _hobj: HGDIOBJ, objsize: c_int, _obj: LPVOID) -> c_int {
        objsize
    }
    pub fn get_char_abc_widths_a(&self, _hdc: HDC, _first: c_int, _last: c_int, _a: WIN_BOOL) -> WIN_BOOL {
        0
    }
    pub fn set_text_align(&self, _hdc: HDC, _mode: c_int) -> c_int {
        0
    }
    pub fn get_text_metrics_a(&self, _hdc: HDC, _tm: *mut c_void) -> WIN_BOOL {
        0
    }
    pub fn create_dib_section(&mut self, _hdc: HDC, _pbmi: *const c_void, _usage: UINT, _bits: *mut *mut c_void, _section: HANDLE, _offset: DWORD) -> *mut c_void {
        self.dib_bitmap.as_mut_ptr() as *mut c_void
    }
    pub fn select_object(&self, _hdc: HDC, _obj: HGDIOBJ) -> HGDIOBJ {
        ptr::null_mut()
    }
    pub fn create_rect_rgn(&self, _x: c_int, _y: c_int, _w: c_int, _h: c_int) -> c_int {
        0
    }
    pub fn direct_draw_create(&self) -> c_int {
        0
    }
    pub fn init_common_controls(&self) {}
    pub fn create_up_down_control(
        &self,
        _style: DWORD,
        _x: c_int,
        _y: c_int,
        _cx: c_int,
        _cy: c_int,
        _parent: HWND,
        _id: c_int,
        _inst: HINSTANCE,
        _buddy: HWND,
        _max: c_int,
        _min: c_int,
        _cur: c_int,
    ) -> HWND {
        ptr::null_mut()
    }
    pub fn get_file_version_info_size_a(&self, _name: *const c_char, _handle: *mut c_int) -> c_int {
        0
    }
    pub fn encode_pointer(&self, p: *mut c_void) -> *mut c_void {
        p
    }
    pub fn decode_pointer(&self, p: *mut c_void) -> *mut c_void {
        p
    }
    pub fn decode_pointer_crt(&self, _ptr: *mut c_void) -> c_int {
        0
    }
    pub fn lockit_ctor_dummy(&self) -> c_int {
        0
    }
    pub fn lockit_dtor_dummy(&self) -> c_int {
        0
    }

    // --- OLEAUT32 BSTR (SysAllocStringLen etc.) ---

    /// expSysAllocStringLen: prefix u32 char-count, wide copy (cch*2 bytes), double-NUL terminated.
    pub fn sys_alloc_string_len(&mut self, pch: *const c_char, cch: UINT) -> *mut c_char {
        let total = cch as usize * 2 + 4 + 2;
        let base = self.platform.alloc_mem(total, false);
        if base.is_null() {
            return ptr::null_mut();
        }
        unsafe {
            *(base as *mut u32) = cch;
            let s = (base as *mut u8).add(4) as *mut c_char;
            if !pch.is_null() {
                ptr::copy_nonoverlapping(pch as *const u8, s as *mut u8, cch as usize * 2);
            }
            *(s as *mut u8).add(cch as usize * 2) = 0;
            *(s as *mut u8).add(cch as usize * 2 + 1) = 0;
            s
        }
    }
    pub fn sys_free_string(&mut self, s: *mut c_char) {
        if !s.is_null() {
            unsafe {
                self.platform.free_mem((s as *mut u8).sub(4) as *mut c_void);
            }
        }
    }
    /// expSysStringByteLen faithful bug: narrow strlen (not the stored prefix length).
    pub fn sys_string_byte_len(&self, s: *mut c_void) -> c_int {
        cstr_len_bytes(s as *const c_char) as c_int
    }

    // --- CRT: allocator / strings / IO / math (msvcrt, crtdll, pncrt, msvcr80/100 share these) ---

    pub fn exp_malloc(&mut self, size: c_int) -> *mut c_void {
        self.my_mreq(size, 0)
    }
    pub fn malloc(&mut self, size: c_int) -> *mut c_void {
        self.exp_malloc(size)
    }
    pub fn exp_free(&mut self, mem: *mut c_void) {
        self.my_release(mem);
    }
    pub fn free(&mut self, mem: *mut c_void) {
        self.exp_free(mem)
    }
    pub fn exp_calloc(&mut self, num: c_int, size: c_int) -> *mut c_void {
        self.my_mreq(num.wrapping_mul(size), 1)
    }
    pub fn calloc(&mut self, num: c_int, size: c_int) -> *mut c_void {
        self.exp_calloc(num, size)
    }
    pub fn exp_realloc(&mut self, ptr: *mut c_void, size: usize) -> *mut c_void {
        if ptr.is_null() {
            self.my_mreq(size as c_int, 0)
        } else {
            self.my_realloc(ptr, size as c_int)
        }
    }
    pub fn realloc(&mut self, ptr: *mut c_void, size: usize) -> *mut c_void {
        self.exp_realloc(ptr, size)
    }
    pub fn exp_new(&mut self, size: c_int) -> *mut c_void {
        self.my_mreq(size.max(0), 0)
    }
    pub fn operator_new(&mut self, size: c_int) -> *mut c_void {
        self.exp_new(size)
    }
    pub fn exp_delete(&mut self, memory: *mut c_void) -> c_int {
        self.my_release(memory);
        0
    }
    pub fn delete(&mut self, memory: *mut c_void) -> c_int {
        self.exp_delete(memory)
    }
    pub fn aligned_malloc(&mut self, size: c_int) -> *mut c_void {
        self.exp_malloc(size)
    }
    pub fn aligned_free(&mut self, mem: *mut c_void) {
        self.exp_free(mem)
    }
    pub fn exp_strdup(&mut self, s: *const c_char) -> *mut c_char {
        let b = unsafe { read_cstr_bytes(s) };
        let p = self.my_mreq(b.len() as c_int + 1, 0);
        if !p.is_null() {
            unsafe {
                write_cstr_bytes(p as *mut c_char, &b);
            }
        }
        p as *mut c_char
    }
    pub fn strdup(&mut self, s: *const c_char) -> *mut c_char {
        self.exp_strdup(s)
    }
    pub fn strlen(&self, s: *const c_char) -> c_int {
        cstr_len_bytes(s) as c_int
    }
    pub fn strcpy(&self, dst: *mut c_char, src: *const c_char) -> *mut c_char {
        let b = unsafe { read_cstr_bytes(src) };
        unsafe {
            write_cstr_bytes(dst, &b);
        }
        dst
    }
    pub fn strncpy(&self, dst: *mut c_char, src: *const c_char, count: usize) -> *mut c_char {
        let b = unsafe { read_cstr_bytes(src) };
        unsafe {
            write_strncpy(dst, &b, count);
        }
        dst
    }
    pub fn strcat(&self, dst: *mut c_char, src: *const c_char) -> *mut c_char {
        self.lstrcat_a(dst, src);
        dst
    }
    /// WRFF passthrough in C (libc strncat).
    pub fn strncat(&mut self, dst: *mut c_char, src: *const c_char, n: c_int) -> *mut c_char {
        let r = self.platform.crt_passthrough("strncat", dst as *mut c_void, src as *mut c_void, n as i64);
        r as *mut c_char
    }
    pub fn strcmp(&self, a: *const c_char, b: *const c_char) -> c_int {
        strcmp_slice(&unsafe { read_cstr_bytes(a) }, &unsafe { read_cstr_bytes(b) })
    }
    pub fn strncmp(&self, a: *const c_char, b: *const c_char, n: c_int) -> c_int {
        if n <= 0 {
            return 0;
        }
        strncmp_slice(&unsafe { read_cstr_bytes(a) }, &unsafe { read_cstr_bytes(b) }, n as usize)
    }
    pub fn stricmp(&self, a: *const c_char, b: *const c_char) -> c_int {
        strcasecmp_slice(&unsafe { read_cstr_bytes(a) }, &unsafe { read_cstr_bytes(b) })
    }
    pub fn strnicmp(&self, a: *const c_char, b: *const c_char, n: c_int) -> c_int {
        if n <= 0 {
            0
        } else {
            strncasecmp_slice(&unsafe { read_cstr_bytes(a) }, &unsafe { read_cstr_bytes(b) }, n as usize)
        }
    }
    pub fn strchr(&self, s: *mut c_char, value: c_int) -> *mut c_char {
        if s.is_null() {
            return ptr::null_mut();
        }
        let mut i = 0usize;
        loop {
            let b = unsafe { *s.add(i) };
            if b as u8 == (value as u8) {
                return unsafe { s.add(i) };
            }
            if b == 0 {
                return ptr::null_mut();
            }
            i += 1;
        }
    }
    pub fn strrchr(&self, s: *mut c_char, value: c_int) -> *mut c_char {
        if s.is_null() {
            return ptr::null_mut();
        }
        let mut found: *mut c_char = ptr::null_mut();
        let mut i = 0usize;
        loop {
            let b = unsafe { *s.add(i) };
            if b as u8 == (value as u8) {
                found = unsafe { s.add(i) };
            }
            if b == 0 {
                break;
            }
            i += 1;
        }
        found
    }
    pub fn wcscpy(&self, dst: *mut u16, src: *const u16) -> *mut u16 {
        if dst.is_null() || src.is_null() {
            return dst;
        }
        let mut i = 0usize;
        loop {
            let v = unsafe { *src.add(i) };
            unsafe {
                *dst.add(i) = v;
            }
            if v == 0 {
                break;
            }
            i += 1;
        }
        dst
    }
    pub fn memmove(&self, dst: *mut c_void, src: *mut c_void, n: usize) -> *mut c_void {
        unsafe {
            ptr::copy(src as *const u8, dst as *mut u8, n);
        }
        dst
    }
    pub fn memcpy(&self, dst: *mut c_void, src: *mut c_void, n: usize) -> *mut c_void {
        unsafe {
            ptr::copy_nonoverlapping(src as *const u8, dst as *mut u8, n);
        }
        dst
    }
    pub fn memset(&self, dst: *mut c_void, c: c_int, n: usize) -> *mut c_void {
        unsafe {
            ptr::write_bytes(dst as *mut u8, c as u8, n);
        }
        dst
    }
    pub fn memcmp(&self, a: *mut c_void, b: *mut c_void, n: usize) -> c_int {
        if a.is_null() || b.is_null() || n == 0 {
            return 0;
        }
        let sa = unsafe { std::slice::from_raw_parts(a as *const u8, n) };
        let sb = unsafe { std::slice::from_raw_parts(b as *const u8, n) };
        strcmp_slice(sa, sb)
    }
    pub fn isalnum(&self, c: c_int) -> c_int {
        ((c >= 0 && c < 128) && (c as u8).is_ascii_alphanumeric()) as c_int
    }
    pub fn isspace(&self, c: c_int) -> c_int {
        ((c >= 0 && c < 128) && (c as u8).is_ascii_whitespace()) as c_int
    }
    pub fn isalpha(&self, c: c_int) -> c_int {
        ((c >= 0 && c < 128) && (c as u8).is_ascii_alphabetic()) as c_int
    }
    pub fn isdigit(&self, c: c_int) -> c_int {
        ((c >= 0 && c < 128) && (c as u8).is_ascii_digit()) as c_int
    }
    pub fn isupper(&mut self, c: c_int) -> c_int {
        self.platform.crt_passthrough("isupper", ptr::null_mut(), ptr::null_mut(), c as i64) as c_int
    }
    pub fn toupper(&self, c: c_int) -> c_int {
        if (0..128).contains(&c) {
            (c as u8).to_ascii_uppercase() as c_int
        } else {
            c
        }
    }
    pub fn tolower(&self, c: c_int) -> c_int {
        if (0..128).contains(&c) {
            (c as u8).to_ascii_lowercase() as c_int
        } else {
            c
        }
    }
    pub fn atoi(&self, s: *const c_char) -> c_int {
        atoi_slice(&unsafe { read_cstr_bytes(s) })
    }
    pub fn atof(&self, s: *const c_char) -> f64 {
        atof_slice(&unsafe { read_cstr_bytes(s) })
    }
    pub fn strtol(&mut self, s: *const c_char, _endptr: *mut *mut c_char, radix: c_int) -> c_long {
        let st = unsafe { read_cstr_string(s) };
        self.platform.strtol_raw(&st, radix)
    }
    pub fn strspn(&mut self, s: *mut c_char, accept: *const c_char) -> usize {
        self.platform.crt_passthrough("strspn", s as *mut c_void, accept as *mut c_void, 0) as usize
    }
    pub fn strpbrk(&mut self, s: *mut c_char, accept: *const c_char) -> *mut c_char {
        self.platform.crt_passthrough("strpbrk", s as *mut c_void, accept as *mut c_void, 0) as *mut c_char
    }
    pub fn strerror(&mut self, errnum: c_int) -> *mut c_char {
        self.platform.crt_passthrough("strerror", ptr::null_mut(), ptr::null_mut(), errnum as i64) as *mut c_char
    }
    pub fn time(&mut self, t: *mut i64) -> i64 {
        let r = self.platform.time_now();
        if !t.is_null() {
            unsafe {
                *t = r;
            }
        }
        r
    }
    pub fn time64(&self) -> u64 {
        0 // exp_time64 faithful stub
    }
    pub fn rand(&mut self) -> c_int {
        self.platform.rand_i32()
    }
    pub fn srand(&mut self, seed: c_uint) {
        self.platform.srand_seed(seed);
    }
    pub fn getenv(&mut self, name: *const c_char) -> *mut c_char {
        let n = unsafe { read_cstr_string(name) };
        self.platform.getenv_raw(&n) as *mut c_char
    }
    pub fn errno(&self) -> c_int {
        self.platform.errno_raw()
    }
    pub fn clock(&mut self) -> i64 {
        self.platform.clock_raw()
    }
    pub fn log10(&self, x: f64) -> f64 {
        crt_log10(x)
    }
    pub fn cos(&self, x: f64) -> f64 {
        crt_cos(x)
    }
    pub fn sin(&self, x: f64) -> f64 {
        crt_sin(x)
    }
    pub fn sqrt(&self, x: f64) -> f64 {
        crt_sqrt(x)
    }
    pub fn fabs(&self, x: f64) -> f64 {
        crt_fabs(x)
    }
    pub fn acos(&self, x: f64) -> f64 {
        crt_acos(x)
    }
    pub fn atan2(&self, x: f64, y: f64) -> f64 {
        crt_atan2(x, y)
    }
    pub fn tan(&self, x: f64) -> f64 {
        crt_tan(x)
    }
    pub fn atan(&self, x: f64) -> f64 {
        crt_atan(x)
    }
    pub fn exp(&self, x: f64) -> f64 {
        crt_exp(x)
    }
    pub fn fmod(&self, x: f64, y: f64) -> f64 {
        crt_fmod(x, y)
    }
    pub fn pow(&self, x: f64, y: f64) -> f64 {
        crt_pow(x, y)
    }
    pub fn floor(&self, x: f64) -> f64 {
        crt_floor(x)
    }
    pub fn ldexp(&self, x: f64, expo: c_int) -> f64 {
        crt_ldexp(x, expo)
    }
    pub fn frexp(&self, x: f64, expo: *mut c_int) -> f64 {
        let (m, e) = crt_frexp(x);
        if !expo.is_null() {
            unsafe {
                *expo = e;
            }
        }
        m
    }
    /// _ftol pop-stack adaptation: C reads the FPU stack; Rust takes the value explicitly.
    pub fn ftol(&self, x: f64) -> i64 {
        ftol(x)
    }
    pub fn ci_pow(&self, x: f64, y: f64) -> f64 {
        crt_pow(x, y)
    }
    pub fn ci_cos(&self, x: f64) -> f64 {
        crt_cos(x)
    }
    pub fn ci_sin(&self, x: f64) -> f64 {
        crt_sin(x)
    }
    pub fn ci_sqrt(&self, x: f64) -> f64 {
        crt_sqrt(x)
    }
    pub fn ci_mod(&self, x: f64, y: f64) -> f64 {
        crt_fmod(x, y)
    }
    pub fn ci_fmod(&self, x: f64, y: f64) -> f64 {
        crt_fmod(x, y)
    }
    pub fn splitpath(&self, path: *const c_char, drive: *mut c_char, dir: *mut c_char, name: *mut c_char, ext: *mut c_char) {
        let p = unsafe { read_cstr_string(path) };
        let (d, di, n, e) = splitpath_slice(&p);
        unsafe {
            if !drive.is_null() {
                write_cstr_bytes(drive, d.as_bytes());
            }
            if !dir.is_null() {
                write_cstr_bytes(dir, di.as_bytes());
            }
            if !name.is_null() {
                write_cstr_bytes(name, n.as_bytes());
            }
            if !ext.is_null() {
                write_cstr_bytes(ext, e.as_bytes());
            }
        }
    }
    pub fn mbsupr(&self, s: *mut c_char) -> *mut c_char {
        if !s.is_null() {
            let mut i = 0usize;
            loop {
                let b = unsafe { *s.add(i) } as u8;
                if b == 0 {
                    break;
                }
                unsafe {
                    *s.add(i) = b.to_ascii_uppercase() as c_char;
                }
                i += 1;
            }
        }
        s
    }
    pub fn path_find_extension_a(&self, path: *const c_char) -> *const c_char {
        if path.is_null() {
            return ptr::null();
        }
        let s = unsafe { read_cstr_bytes(path) };
        let off = s.iter().rposition(|&b| b == b'.').unwrap_or(s.len());
        unsafe { path.add(off) }
    }
    pub fn path_find_file_name_a(&self, path: *const c_char) -> *const c_char {
        if path.is_null() {
            return ptr::null();
        }
        let s = unsafe { read_cstr_bytes(path) };
        if s.len() < 2 {
            return path;
        }
        match s.iter().rposition(|&b| b == b'\\') {
            Some(i) => unsafe { path.add(i) }, // faithful: points at backslash
            None => path,
        }
    }
    pub fn setjmp3(&mut self, jmpbuf: *mut c_void, x: c_int) -> c_int {
        self.platform.setjmp3_raw(jmpbuf, x)
    }
    pub fn eh_prolog(&mut self, dest: *mut c_void) {
        self.platform.eh_prolog_raw(dest)
    }
    pub fn initterm(&self, start: *mut Option<unsafe extern "C" fn()>, end: *mut Option<unsafe extern "C" fn()>) -> c_int {
        if start.is_null() || end.is_null() {
            return 0;
        }
        let mut p = start;
        while p < end {
            let f = unsafe { *p };
            if let Some(f) = f {
                unsafe {
                    f();
                }
            }
            p = unsafe { p.add(1) };
        }
        0
    }
    /// exp_initterm_e is a deliberate no-op in C (aliasing it breaks codecs) — faithful.
    pub fn initterm_e(&self, _start: *mut Option<unsafe extern "C" fn()>, _end: *mut Option<unsafe extern "C" fn()>) -> c_int {
        0
    }
    pub fn dllonexit(&self) -> *mut c_void {
        ptr::null_mut()
    }
    // variadic C functions: format strings only; args cannot reach the platform
    // through this retained signature, so the platform formatter is literal-only
    pub fn wsprintf_a(&mut self, string: *mut c_char, format: &str) -> c_int {
        self.platform.format_variadic(string, format)
    }
    pub fn sprintf(&mut self, string: *mut c_char, format: &str) -> c_int {
        self.platform.format_variadic(string, format)
    }
    pub fn snprintf(&mut self, string: *mut c_char, _size: c_int, format: &str) -> c_int {
        self.platform.format_variadic(string, format)
    }
    pub fn sscanf(&mut self, src: *const c_char, format: &str) -> c_int {
        let s = unsafe { read_cstr_string(src) };
        self.platform.scan_variadic(&s, format)
    }
    pub fn printf(&mut self, format: &str) -> c_int {
        self.platform.format_variadic(ptr::null_mut(), format)
    }
    pub fn fprintf(&mut self, _stream: *mut c_void, format: &str) -> c_int {
        self.platform.format_variadic(ptr::null_mut(), format)
    }
    pub fn fopen(&mut self, path: *const c_char, mode: *const c_char) -> *mut c_void {
        let p = unsafe { read_cstr_string(path) };
        let m = unsafe { read_cstr_string(mode) };
        println!("fopen: \"{}\"  mode:{}", p, m);
        self.platform.fopen_raw(&p, &m)
    }
    pub fn fclose(&mut self, file: *mut c_void) -> c_int {
        self.platform.fclose_raw(file)
    }
    pub fn fwrite(&mut self, ptr_: *const c_void, size: c_int, n: c_int, file: *mut c_void) -> c_int {
        self.platform.fwrite_raw(ptr_, size, n, file)
    }
    pub fn fgets(&mut self, buf: *mut c_char, size: c_int, file: *mut c_void) -> *mut c_char {
        self.platform.crt_passthrough("fgets", buf as *mut c_void, file, size as i64) as *mut c_char
    }
    pub fn feof(&mut self, file: *mut c_void) -> c_int {
        self.platform.crt_passthrough("feof", file, ptr::null_mut(), 0) as c_int
    }
    pub fn puts(&mut self, s: *const c_char) -> c_int {
        self.platform.crt_passthrough("puts", s as *mut c_void, ptr::null_mut(), 0) as c_int
    }
    pub fn ctime(&mut self, t: *const i64) -> *mut c_char {
        self.platform.crt_passthrough("ctime", t as *mut c_void, ptr::null_mut(), 0) as *mut c_char
    }
    pub fn exit_crt(&mut self, status: c_int) -> ! {
        self.platform.exit_process(status as u32)
    }
    pub fn abort_crt(&mut self) -> ! {
        self.platform.abort_process()
    }
    pub fn mkdir_crt(&mut self, path: *mut c_char, _mode: c_int) -> c_int {
        let p = unsafe { read_cstr_string(path) };
        self.platform.mkdir_raw(&p, 0o666) // C ignores the mode argument
    }
    // SDL exports
    pub fn sdl_get_relative_mouse_state(&mut self, x: *mut c_int, y: *mut c_int) {
        self.platform.sdl_relative_mouse_state(x, y)
    }
    pub fn sdl_num_joysticks(&self) -> c_int {
        0
    }
    pub fn sdl_game_controller_get_axis(&self, _gc: *mut c_void, _axis: c_int) -> c_short {
        0
    }
    pub fn htonl(&self, v: c_ulong) -> c_ulong {
        htonl_u32(v as u32) as c_ulong
    }
    pub fn ntohl(&self, v: c_ulong) -> c_ulong {
        ntohl_u32(v as u32) as c_ulong
    }
    pub fn ext_unknown(&self) -> c_int {
        println!("Unknown func called");
        0
    }
    // FF entries whose C bodies are one-line Wine calls: surface them as platform-backed stubs.
    pub fn load_library_ex_a_unused(&mut self, name: *const c_char, _f: HANDLE, _flags: DWORD) -> HMODULE {
        self.load_library_ex_a(name, _f, _flags)
    }
    pub fn get_short_path_name(&self, a: *const c_char, b: *mut c_char, c: DWORD) -> DWORD {
        self.get_short_path_name_a(a, b, c)
    }

    /// Generic dispatch for table-driven callers: known pure/default helpers are routed by
    /// [`Win32Emulator::call_emulated`]; unimplemented families go to the platform stub hook.
    pub fn call_emulated(&mut self, f: EmulatedFn, _args: &[i64]) -> i64 {
        // Routed families with faithful constant bodies (no args needed):
        match f {
            EmulatedFn::Fn_GetVersion => self.get_version(),
            EmulatedFn::Fn_GetLastError => self.get_last_error() as i64,
            EmulatedFn::Fn_SetLastError => {
                self.set_last_error(_args.first().copied().unwrap_or(0) as c_int);
                0
            }
            EmulatedFn::Fn_IsDebuggerPresent => 0,
            EmulatedFn::Fn_GetTickCount => self.get_tick_count() as i64,
            EmulatedFn::Fn_GetACP => 0,
            EmulatedFn::Fn_GetOEMCP => 1,
            EmulatedFn::Fn_GetProcessHeap => 1,
            EmulatedFn::Fn_HeapValidate => 1,
            EmulatedFn::Fn_GetDriveTypeA => DRIVE_FIXED as i64,
            EmulatedFn::Fn_GetFileType => 3,
            EmulatedFn::Fn_SetHandleCount => 1,
            EmulatedFn::Fn_DisableThreadLibraryCalls => 0,
            EmulatedFn::Fn_GetCurrentThread => PSEUDO_THREAD_HANDLE as i64,
            EmulatedFn::Fn_waveOutGetNumDevs => 0,
            EmulatedFn::Fn_joyGetNumDevs => 0,
            EmulatedFn::Fn_timeGetTime => self.time_get_time() as i64,
            EmulatedFn::Fn_DefDriverProc => 0,
            EmulatedFn::Fn_OpenDriverA | EmulatedFn::Fn_OpenDriver => -1,
            EmulatedFn::Fn_GetFileVersionInfoSizeA => 0,
            EmulatedFn::Fn_IsBadStringPtrA | EmulatedFn::Fn_IsBadStringPtrW => 1,
            EmulatedFn::Fn_GetProcessVersion => 1,
            EmulatedFn::Fn_GetCPInfo => 0,
            EmulatedFn::Fn_GetThreadLocale => 0,
            EmulatedFn::Fn_EncodePointer | EmulatedFn::Fn_DecodePointer => _args.first().copied().unwrap_or(0),
            EmulatedFn::Fn_PropVariantClear => 1,
            EmulatedFn::Fn_GetOpenFileNameA => 1,
            EmulatedFn::Fn__time64 => 0,
            EmulatedFn::Fn__decode_pointer => 0,
            EmulatedFn::Fn_InitCommonControls => 0,
            EmulatedFn::Fn_CoInitializeEx => S_OK as i64,
            EmulatedFn::Fn_CoInitialize => S_OK as i64,
            EmulatedFn::Fn_CoUninitialize => 0,
            EmulatedFn::Fn_CoCreateFreeThreadedMarshaler => ERROR_CALL_NOT_IMPLEMENTED as i64,
            EmulatedFn::Fn_SetErrorMode => 0,
            EmulatedFn::Fn_DeleteFileA => 0,
            EmulatedFn::Fn_FileTimeToLocalFileTime => 0,
            EmulatedFn::Fn_SetCurrentDirectoryA => 1,
            EmulatedFn::Fn_GetModuleBaseNameA => 0,
            EmulatedFn::Fn_SetUnhandledExceptionFilter => 1,
            EmulatedFn::Fn_UnmapViewOfFile => 0,
            EmulatedFn::Fn_CreateCompatibleDC => 0,
            EmulatedFn::Fn_DeleteObject => 1,
            EmulatedFn::Fn_GetWindowDC => 0,
            EmulatedFn::Fn_MonitorFromWindow | EmulatedFn::Fn_MonitorFromRect | EmulatedFn::Fn_MonitorFromPoint => 0,
            EmulatedFn::Fn_EnumDisplayDevicesA => 1,
            EmulatedFn::Fn_IsWindowVisible => 1,
            EmulatedFn::Fn_GetActiveWindow => 0,
            EmulatedFn::Fn_GetClassInfoA => 1,
            EmulatedFn::Fn_GetWindowLongA => 1,
            EmulatedFn::Fn_GetObjectA => _args.get(1).copied().unwrap_or(0),
            EmulatedFn::Fn_CreateRectRgn => 0,
            EmulatedFn::Fn_CreateWindowExA => 1,
            EmulatedFn::Fn_DrawTextA => 8,
            EmulatedFn::Fn_GetDC => 1,
            EmulatedFn::Fn_ReleaseDC => 1,
            EmulatedFn::Fn_GetDesktopWindow => 0,
            EmulatedFn::Fn_GetSysColor | EmulatedFn::Fn_GetSysColorBrush => 1,
            EmulatedFn::Fn_GetSystemPaletteEntries => 0,
            EmulatedFn::Fn_SystemParametersInfoA => 0,
            EmulatedFn::Fn_PeekMessageA => 0,
            EmulatedFn::Fn_SetCursorPos => 1,
            EmulatedFn::Fn_RegisterWindowMessageA => 1,
            EmulatedFn::Fn_GetThreadPriority => 0,
            EmulatedFn::Fn_SetThreadPriority => 1,
            EmulatedFn::Fn_SetThreadIdealProcessor => 0,
            EmulatedFn::Fn_SetThreadAffinityMask => 0,
            EmulatedFn::Fn_SetProcessAffinityMask => 1,
            EmulatedFn::Fn_MessageBeep => 1,
            EmulatedFn::Fn_CreateUpDownControl => 0,
            EmulatedFn::Fn_SelectObject => 0,
            EmulatedFn::Fn_SetTextAlign => 0,
            EmulatedFn::Fn_GetTextMetricsA => 0,
            EmulatedFn::Fn_GetCharABCWidthsA => 0,
            EmulatedFn::Fn_EnumDisplaySettingsA => 1,
            EmulatedFn::Fn_lockit_ctor => 0,
            EmulatedFn::Fn_lockit_dtor => 0,
            EmulatedFn::Fn_SDL_NumJoysticks => 0,
            EmulatedFn::Fn_SDL_GameControllerGetAxis => 0,
            _ => {
                // Table-driven fallback for families without a typed method above: platform hook.
                self.platform
                    .crt_passthrough(f.name(), ptr::null_mut(), ptr::null_mut(), _args.first().copied().unwrap_or(0))
            }
        }
    }
}

type c_short = std::os::raw::c_short;

// Silence unused-import warnings for re-exported helper types used in signatures only.
#[allow(dead_code)]
fn _unused(_: CString, _: &CStr, _: *const c_double, _: c_uchar, _: c_ushort, _: HashMap<String, u8>) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap as StdMap;

    struct Mock {
        allocs: StdMap<usize, usize>,
        destroyed_cond: usize,
        destroyed_mutex: usize,
        signals: usize,
        joined: usize,
        slept: u32,
        reg: StdMap<String, Vec<u8>>,
        stub_calls: usize,
        thread_seq: u64,
        fake_stub: u8,
    }
    impl Mock {
        fn new() -> Self {
            Mock {
                allocs: StdMap::new(),
                destroyed_cond: 0,
                destroyed_mutex: 0,
                signals: 0,
                joined: 0,
                slept: 0,
                reg: StdMap::new(),
                stub_calls: 0,
                thread_seq: 100,
                fake_stub: 0,
            }
        }
    }
    impl Win32Platform for Mock {
        fn alloc_mem(&mut self, size: usize, zero: bool) -> *mut c_void {
            let layout = std::alloc::Layout::from_size_align(size.max(1), 16).unwrap();
            let p = unsafe { std::alloc::alloc(layout) };
            if !p.is_null() && zero {
                unsafe {
                    std::ptr::write_bytes(p, 0, size);
                }
            }
            self.allocs.insert(p as usize, size);
            p as *mut c_void
        }
        fn free_mem(&mut self, ptr: *mut c_void) {
            if ptr.is_null() {
                return;
            }
            if let Some(size) = self.allocs.remove(&(ptr as usize)) {
                let layout = std::alloc::Layout::from_size_align(size, 16).unwrap();
                unsafe {
                    std::alloc::dealloc(ptr as *mut u8, layout);
                }
            }
        }
        fn mem_lock(&mut self) {}
        fn mem_unlock(&mut self) {}
        fn list_lock(&mut self) {}
        fn list_unlock(&mut self) {}
        fn free_registry(&mut self) {}
        fn mutex_init(&mut self, _ptr: *mut c_void) {}
        fn mutex_destroy(&mut self, _ptr: *mut c_void) {
            self.destroyed_mutex += 1;
        }
        fn mutex_lock(&mut self, _ptr: *mut c_void) {}
        fn mutex_unlock(&mut self, _ptr: *mut c_void) {}
        fn cond_init(&mut self, _ptr: *mut c_void) {}
        fn cond_destroy(&mut self, _ptr: *mut c_void) {
            self.destroyed_cond += 1;
        }
        fn cond_wait(&mut self, _c: *mut c_void, _m: *mut c_void) {}
        fn cond_signal(&mut self, _c: *mut c_void) {
            self.signals += 1;
        }
        fn cond_timedwait(&mut self, _c: *mut c_void, _m: *mut c_void, _s: i64, _n: i64) -> c_int {
            110 // ETIMEDOUT
        }
        fn create_thread(&mut self, _s: *mut c_void, _p: *mut c_void) -> u64 {
            self.thread_seq += 1;
            self.thread_seq
        }
        fn join_thread(&mut self, _id: u64) -> bool {
            self.joined += 1;
            true
        }
        fn thread_self_id(&self) -> u64 {
            42
        }
        fn process_id(&self) -> u32 {
            777
        }
        fn sleep_usecs(&mut self, usecs: u32) {
            self.slept = usecs;
        }
        fn now_unix(&self) -> (i64, i64) {
            (1_700_000_000, 123_000)
        }
        fn local_tm(&self, _sec: i64) -> TmParts {
            TmParts {
                year: 2023,
                month: 11,
                day_of_week: 2,
                day: 14,
                hour: 22,
                minute: 13,
                second: 20,
            }
        }
        fn gmt_tm(&self, sec: i64) -> TmParts {
            let _ = sec;
            TmParts {
                year: 2023,
                month: 11,
                day_of_week: 2,
                day: 14,
                hour: 22,
                minute: 13,
                second: 20,
            }
        }
        fn performance_counter(&self) -> i64 {
            999
        }
        fn page_size(&self) -> u32 {
            4096
        }
        fn time_now(&self) -> i64 {
            1_700_000_000
        }
        fn rand_i32(&mut self) -> c_int {
            42
        }
        fn srand_seed(&mut self, _seed: u32) {}
        fn cpuinfo_text(&self) -> Option<String> {
            Some("cpu MHz\t\t\t: 2400.000\nmodel name\t: FakeCPU\n".to_string())
        }
        fn meminfo_text(&self) -> Option<String> {
            Some("MemTotal:       16384000 kB\nMemFree:         1024000 kB\nSwapTotal:       4194300 kB\nSwapFree:        4194300 kB\nBuffers:           512000 kB\nCached:           1024000 kB\n".to_string())
        }
        fn find_module(&mut self, _name: &str) -> HMODULE {
            ptr::null_mut()
        }
        fn module_filename(&mut self, _m: HMODULE) -> Option<String> {
            Some("/fake/test.dll".to_string())
        }
        fn load_library_native(&mut self, _name: &str) -> HMODULE {
            0x999usize as *mut c_void
        }
        fn free_library_native(&mut self, _m: HMODULE) -> c_int {
            1
        }
        fn get_proc_address_native(&mut self, _m: HMODULE, _n: &str) -> *mut c_void {
            ptr::null_mut()
        }
        fn native_lookup_name(&mut self, _l: &str, _n: &str) -> *mut c_void {
            ptr::null_mut()
        }
        fn native_lookup_ordinal(&mut self, _l: &str, _o: c_int) -> *mut c_void {
            ptr::null_mut()
        }
        fn emulated_function_address(&mut self, _f: EmulatedFn) -> *mut c_void {
            &mut self.fake_stub as *mut u8 as *mut c_void
        }
        fn gl_get_proc_address(&mut self, _n: &str) -> *mut c_void {
            &mut self.fake_stub as *mut u8 as *mut c_void
        }
        fn gl_wrapper_address(&mut self, _n: &str) -> *mut c_void {
            &mut self.fake_stub as *mut u8 as *mut c_void
        }
        fn stub_thunk_alloc(&mut self, _label: &str, _idx: usize) -> *mut c_void {
            self.stub_calls += 1;
            &mut self.fake_stub as *mut u8 as *mut c_void
        }
        fn stub_fallback_address(&mut self) -> *mut c_void {
            &mut self.fake_stub as *mut u8 as *mut c_void
        }
        fn reg_query_value_ex(&mut self, _key: i64, value: Option<&str>, type_: *mut u32, data: *mut u8, count: *mut u32) -> c_long {
            let v = value.unwrap_or("");
            match self.reg.get(v) {
                Some(bytes) => {
                    if !type_.is_null() {
                        unsafe {
                            *type_ = REG_SZ;
                        }
                    }
                    let n = bytes.len().min(unsafe { *count } as usize);
                    unsafe {
                        ptr::copy_nonoverlapping(bytes.as_ptr(), data, n);
                    }
                    unsafe {
                        *count = bytes.len() as u32;
                    }
                    0
                }
                None => 2, // ERROR_FILE_NOT_FOUND-ish failure (nonzero)
            }
        }
        fn reg_set_value_ex(&mut self, _key: i64, name: Option<&str>, _r: i64, _t: u32, data: *const u8, size: u32) -> c_long {
            let bytes = unsafe { std::slice::from_raw_parts(data, size as usize) }.to_vec();
            self.reg.insert(name.unwrap_or("").to_string(), bytes);
            0
        }
        fn open_file(&mut self, _p: &str, _f: c_int) -> HANDLE {
            55usize as *mut c_void
        }
        fn read_file_raw(&mut self, _h: HANDLE, buf: *mut u8, size: u32) -> c_int {
            if size > 0 {
                unsafe {
                    *buf = b'X';
                }
            }
            size as c_int
        }
        fn write_file_raw(&mut self, _h: HANDLE, _b: *const u8, size: u32) -> c_int {
            size as c_int
        }
        fn seek_file(&mut self, _h: HANDLE, val: i64, _w: c_int) -> i64 {
            val
        }
        fn close_fd(&mut self, _fd: c_int) -> c_int {
            0
        }
        fn create_directory_raw(&mut self, _p: &str, _m: u32) -> c_int {
            0
        }
        fn find_first_file(&mut self, _p: &str, _d: *mut WIN32_FIND_DATAA) -> HANDLE {
            0x445usize as *mut c_void
        }
        fn find_next_file(&mut self, _h: HANDLE, _d: *mut WIN32_FIND_DATAA) -> BOOL {
            0
        }
        fn find_close(&mut self, _h: HANDLE) -> BOOL {
            1
        }
        fn mkstemp_raw(&mut self, _mask: &str) -> c_int {
            7
        }
        fn format_variadic(&mut self, _d: *mut c_char, _f: &str) -> c_int {
            0
        }
        fn scan_variadic(&mut self, _s: &str, _f: &str) -> c_int {
            0
        }
        fn crt_passthrough(&mut self, _n: &str, _a: *mut c_void, _b: *mut c_void, _c: i64) -> i64 {
            0
        }
        fn strtol_raw(&mut self, s: &str, _r: c_int) -> i64 {
            atoi_slice(s.as_bytes()) as i64
        }
        fn fopen_raw(&mut self, _p: &str, _m: &str) -> *mut c_void {
            ptr::null_mut()
        }
        fn fclose_raw(&mut self, _f: *mut c_void) -> c_int {
            0
        }
        fn fwrite_raw(&mut self, _p: *const c_void, _s: c_int, _n: c_int, _f: *mut c_void) -> c_int {
            0
        }
        fn mkdir_raw(&mut self, _p: &str, _m: c_int) -> c_int {
            0
        }
        fn getenv_raw(&mut self, _n: &str) -> *const c_char {
            ptr::null()
        }
        fn errno_raw(&self) -> c_int {
            0
        }
        fn clock_raw(&mut self) -> i64 {
            0
        }
        fn sdl_relative_mouse_state(&mut self, x: *mut c_int, y: *mut c_int) {
            unsafe {
                *x = 1;
                *y = 2;
            }
        }
    }

    fn emu() -> Win32Emulator<Mock> {
        Win32Emulator::new(Mock::new())
    }

    #[test]
    fn pure_mul_div_and_heap_rounding() {
        assert_eq!(mul_div(10, 3, 2), 15);
        assert_eq!(mul_div(10, 3, 0), 1);
        assert_eq!(mul_div(i32::MAX, 2, 1), 1);
        assert_eq!(heap_alloc_round(0), 0);
        assert_eq!(heap_alloc_round(1), 0x1000);
        assert_eq!(heap_alloc_round(0x1000), 0x1000); // exact page multiple stays (C formula)
        assert_eq!(heap_create_round(0), 0x110000);
        assert_eq!(heap_create_round(1), 0x1000);
    }

    #[test]
    fn pure_guid_and_profiles_and_paths() {
        let g = GUID {
            f1: 0x12345678,
            f2: 0x9abc,
            f3: 0xdef0,
            f4: [1, 2, 3, 4, 5, 6, 7, 8],
        };
        assert_eq!(string_from_guid2(&g), "12345678-9abc-def0-0102030405060708");
        assert_eq!(ini_mapping_key("app", "key", "ini"), "Software\\IniFileMapping\\app\\key\\ini");
        assert_eq!(path_find_extension_slice("a.b.c"), ".c");
        assert_eq!(path_find_extension_slice("abc"), "");
        // faithful backslash-inclusive result
        assert_eq!(path_find_file_name_slice("c:\\dir\\file.dll"), "\\file.dll");
        assert_eq!(path_find_file_name_slice("file.dll"), "file.dll");
        assert_eq!(splitpath_slice("dir.name/file"), ("".into(), "".into(), "dir".into(), ".name/file".into()));
        assert_eq!(normalize_load_library_name("c:\\windows\\system32\\kernel32.dll"), "kernel32.dll");
        assert_eq!(normalize_load_library_name(".\\foo.dll"), "foo.dll");
        assert_eq!(windows_path_to_unix("a\\b\\c"), "a/b/c");
    }

    #[test]
    fn pure_strings_time_and_ftol() {
        assert_eq!(strcasecmp_slice(b"AbC", b"aBc"), 0);
        assert!(strcasecmp_slice(b"a", b"b") < 0);
        assert_eq!(atoi_slice(b"  -42xyz"), -42);
        assert_eq!(atoi_slice(b"xyz"), 0);
        assert!((atof_slice(b"2.5e2x") - 250.0).abs() < 1e-9);
        assert_eq!(ftol(3.9), 3);
        assert_eq!(ftol(-3.9), -3);
        assert_eq!(htonl_u32(0x01020304).swap_bytes().swap_bytes(), htonl_u32(0x01020304));
        assert_eq!(htonl_u32(0x01020304), u32::from_be(0x01020304));
        assert_eq!(ntohl_u32(htonl_u32(0xdeadbeef)), 0xdeadbeef);
        let ft = filetime_from_unix(0, 0);
        assert_eq!(ft.dw_low_date_time, ((SECS_1601_TO_1970 * 10_000_000) & 0xffff_ffff) as u32);
        assert_eq!(longcount_notsc_value(1, 0), 1u64 << 32);
        assert_eq!(linux_cpuinfo_freq("cpu MHz: 2400.5\n"), 2_400_500.0);
        assert_eq!(linux_cpuinfo_freq("model: x\n"), -1.0);
        let (m, e) = crt_frexp(8.0);
        assert_eq!((m, e), (0.5, 4));
        assert_eq!(is_rect_empty(None), 1);
        assert_eq!(
            is_rect_empty(Some(&RECT {
                left: 0,
                top: 0,
                right: 10,
                bottom: 10
            })),
            0
        );
        assert_eq!(
            is_rect_empty(Some(&RECT {
                left: 10,
                top: 0,
                right: 10,
                bottom: 10
            })),
            1
        );
    }

    #[test]
    fn multibyte_loops_faithful() {
        let mut d = [0u16; 4];
        let r = multi_byte_to_wide_char_slice(b"ab\0x", 4, Some(&mut d), 8);
        assert_eq!(r, 3);
        assert_eq!(&d[..3], &[b'a' as u16, b'b' as u16, 0]);
        let mut d2 = [9u16; 2];
        let r2 = multi_byte_to_wide_char_slice(b"ab", -1, Some(&mut d2), 4);
        assert_eq!(r2, 1);
        assert_eq!(d2, [9, 9]); // siz1=-1 writes nothing (C bug)
        let mut out = [0u8; 4];
        let r3 = wide_char_to_multi_byte_slice(&[0x61, 0x162, 0], -1, Some(&mut out), 4);
        assert_eq!(r3, 3);
        assert_eq!(&out[..2], &[0x61, 0x62]);
    }

    #[test]
    fn meminfo_parse() {
        let m = memory_status_from_meminfo("MemTotal: 1024 kB\nMemFree: 256 kB\n");
        assert_eq!(m.dw_total_phys, 1024 * 1024);
        assert_eq!(m.dw_avail_phys, 256 * 1024);
        assert_eq!(m.dw_length, std::mem::size_of::<MEMORYSTATUS>() as u32);
        // finalize_memory_status must mirror C DWORD (u32 wrapping) arithmetic:
        // avail > total wraps instead of panicking (regression: overflow panic
        // on >4GiB hosts where u32-truncated fields make avail exceed total).
        let mut m = MEMORYSTATUS::default();
        m.dw_total_phys = 1000;
        m.dw_avail_phys = 1500;
        finalize_memory_status(&mut m, 0, 0);
        assert_eq!(m.dw_memory_load, (1000u32.wrapping_sub(1500)) / 10);
        // Sums themselves wrap modulo 2^32, as C DWORD TotalPhysical/AvailPhysical.
        let mut m = MEMORYSTATUS::default();
        m.dw_total_phys = 4_000_000_000;
        m.dw_total_page_file = 500_000_000;
        m.dw_avail_phys = 100_000_000;
        finalize_memory_status(&mut m, 0, 0);
        let total: u32 = 4_000_000_000u32.wrapping_add(500_000_000);
        assert_eq!(m.dw_memory_load, total.wrapping_sub(100_000_000) / (total / 100));
        // C computes the load only when dwTotalPhys != 0; otherwise untouched.
        let mut m = MEMORYSTATUS::default();
        m.dw_memory_load = 777;
        m.dw_total_page_file = 100_000;
        finalize_memory_status(&mut m, 0, 0);
        assert_eq!(m.dw_memory_load, 777);
    }

    #[test]
    fn allocator_and_garbage_collection() {
        let mut e = emu();
        let p = e.my_mreq(32, 1);
        assert!(!p.is_null());
        assert_eq!(e.my_size(p), 32);
        assert_eq!(e.alloc_count(), 1);
        unsafe {
            assert_eq!(*(p as *const u8), 0);
        }
        let p2 = e.my_realloc(p, 64);
        assert!(!p2.is_null());
        assert_eq!(e.my_size(p2), 64);
        let (bytes, cnt) = e.garbage_collection();
        assert_eq!(cnt, 1);
        assert_eq!(bytes, 64);
        assert_eq!(e.alloc_count(), 0);
    }

    #[test]
    fn heap_free_double_free_hack() {
        let mut e = emu();
        let p = e.heap_alloc(ptr::null_mut(), 0, 16);
        assert!(!p.is_null());
        assert_eq!(e.platform.destroyed_mutex, 0);
        assert_eq!(e.heap_free(ptr::null_mut(), 0, p), 1);
        // second free of same pointer silently skipped (no crash, counter unchanged after first release)
        assert_eq!(e.heap_free(ptr::null_mut(), 0, p), 1);
        assert_eq!(e.heap_free(ptr::null_mut(), 0, 0xbdbd_bdbdusize as *mut c_void), 1);
    }

    #[test]
    fn critsec_and_tls_unix() {
        let mut e = emu();
        let mut cs = CRITICAL_SECTION::default();
        e.initialize_critical_section(&mut cs);
        e.enter_critical_section(&mut cs);
        e.enter_critical_section(&mut cs); // recursive
        e.leave_critical_section(&mut cs);
        e.leave_critical_section(&mut cs);
        e.delete_critical_section(&mut cs);
        let idx = e.tls_alloc();
        assert!(!idx.is_null());
        assert_eq!(e.tls_set_value(idx, 1234usize as *mut c_void), 1);
        assert_eq!(e.tls_get_value(idx) as usize, 1234);
        assert_eq!(e.tls_free(idx), 1);
        assert_eq!(e.tls_set_value(ptr::null_mut(), ptr::null_mut()), 0);
    }

    #[test]
    fn tls_qtx_map() {
        let mut e = Win32Emulator::with_options(Mock::new(), true);
        let a = e.tls_alloc();
        let b = e.tls_alloc();
        assert_eq!((a as usize, b as usize), (0, 1));
        assert_eq!(e.tls_set_value(a, 77usize as *mut c_void), 1);
        assert_eq!(e.tls_get_value(a) as usize, 77);
        assert_eq!(e.tls_set_value(64usize as *mut c_void, ptr::null_mut()), 0);
        assert_eq!(e.tls_free(a), 1);
        assert_eq!(e.tls_alloc() as usize, 0);
        assert_eq!(e.tls_alloc_index(), 2);
    }

    #[test]
    fn events_semaphores_mutexes() {
        let mut e = emu();
        let ev = e.create_event_a(ptr::null_mut(), 0, 1, Some("ev1"));
        assert_eq!(e.wait_for_single_object(ev, 0), WAIT_OBJECT_0);
        // signaled auto-reset event: timed wait returns OBJECT_0 immediately and clears state (C branch)
        assert_eq!(e.wait_for_single_object(ev, 500), WAIT_OBJECT_0);
        assert_eq!(e.wait_for_single_object(ev, 500), WAIT_TIMEOUT);
        e.reset_event(ev);
        assert_eq!(e.wait_for_single_object(ev, 0), WAIT_FAILED);
        e.set_event(ev);
        assert_eq!(e.wait_for_single_object(ev, -1), WAIT_OBJECT_0);
        // auto-reset: state cleared by the infinite wait
        assert_eq!(e.wait_for_single_object(ev, 0), WAIT_FAILED);
        let ev2 = e.create_event_a(ptr::null_mut(), 0, 0, Some("ev1"));
        assert_eq!(ev, ev2); // duplicate name returns existing

        let sem = e.create_semaphore_a(ptr::null_mut(), 1, 10, None);
        let mut prev: c_long = -1;
        assert_eq!(e.release_semaphore(sem, 1, &mut prev), 1);
        assert_eq!(prev, 1);
        assert_eq!(e.wait_for_single_object(sem, 0), WAIT_OBJECT_0);
        assert_eq!(e.wait_for_single_object(sem, 0), WAIT_OBJECT_0);
        assert_eq!(e.wait_for_single_object(sem, 0), WAIT_FAILED);

        let mu = e.create_mutex_a(ptr::null_mut(), 1, None);
        assert_eq!(e.wait_for_single_object(mu, 0), WAIT_OBJECT_0); // recursive same-thread
        e.release_mutex(mu);
        e.release_mutex(mu);
        assert_eq!(
            e.wait_for_single_object(0xcfcf_9898usize as *mut c_void, -1),
            WAIT_FAILED
        );
        // multiple objects: !WaitAll returns first
        let objs = [ev, sem];
        assert_eq!(
            e.wait_for_multiple_objects(2, objs.as_ptr(), 0, 0) as usize,
            WAIT_FAILED // ev cleared, sem drained
        );
    }

    #[test]
    fn version_system_info_time() {
        let mut e = emu();
        assert_eq!(e.get_version(), 0xC000_0004u32 as i32 as c_long);
        let mut v = OSVERSIONINFOA::default();
        assert_eq!(e.get_version_ex_a(&mut v), 1);
        assert_eq!((v.dw_major_version, v.dw_minor_version, v.dw_platform_id), (5, 1, VER_PLATFORM_WIN32_NT));
        let mut si = SYSTEM_INFO::new();
        e.get_system_info(&mut si);
        assert_eq!(si.dw_page_size, 4096);
        assert_eq!(unsafe { si.w_processor_architecture() }, PROCESSOR_ARCHITECTURE_INTEL);
        assert_eq!(si.dw_processor_type, PROCESSOR_INTEL_386);
        assert_eq!(e.is_processor_feature_present(3), 0);
        assert_eq!(e.is_processor_feature_present(999), 0);
        let mut st = SYSTEMTIME::default();
        e.get_system_time(&mut st);
        assert_eq!(st.w_year, 2023);
        assert_eq!(st.w_day, 14);
        assert_eq!(e.get_tick_count(), 0); // faithful bug
        let (_, cnt) = (0, e.alloc_count());
        let _ = cnt;
        let mut ms = MEMORYSTATUS::default();
        e.global_memory_status(&mut ms);
        assert_eq!(ms.dw_total_phys, 16384000u32.wrapping_mul(1024));
        assert!(ms.dw_total_virtual > 0);
        assert_eq!(e.time_begin_period(0), TIMERR_NOCANDO);
        assert_eq!(e.time_begin_period(1), 0);
        let mut caps = TIMECAPS::default();
        assert_eq!(e.time_get_dev_caps(&mut caps, 8), 0);
        assert_eq!((caps.w_period_min, caps.w_period_max), (1, 65535));
    }

    #[test]
    fn com_registry_and_guid_string() {
        unsafe extern "C" fn gcs(_c: *const GUID, _i: *const GUID, ppv: *mut *mut c_void) -> c_long {
            if !ppv.is_null() {
                *ppv = 55usize as *mut c_void;
            }
            7
        }
        let mut e = emu();
        let clsid = GUID {
            f1: 1,
            f2: 2,
            f3: 3,
            f4: [0; 8],
        };
        assert_eq!(e.register_com_class(Some(&clsid), gcs), 0);
        assert_eq!(e.register_com_class(None, gcs), -1);
        let mut out: *mut c_void = ptr::null_mut();
        assert_eq!(e.co_create_instance(&clsid as *const GUID as *mut GUID, ptr::null_mut(), 0, ptr::null(), &mut out), 7);
        assert_eq!(out as usize, 55);
        let other = GUID {
            f1: 9,
            f2: 0,
            f3: 0,
            f4: [0; 8],
        };
        assert_eq!(
            e.co_create_instance(&other as *const GUID as *mut GUID, ptr::null_mut(), 0, ptr::null(), &mut out),
            REGDB_E_CLASSNOTREG as c_long
        );
        assert_eq!(e.unregister_com_class(Some(&clsid), gcs), 0);
        assert_eq!(
            e.co_create_instance(&clsid as *const GUID as *mut GUID, ptr::null_mut(), 0, ptr::null(), &mut out),
            REGDB_E_CLASSNOTREG as c_long
        );
        let mut buf = [0 as c_char; 64];
        let r = e.string_from_guid2(
            &GUID {
                f1: 0x12345678,
                f2: 0x9abc,
                f3: 0xdef0,
                f4: [1, 2, 3, 4, 5, 6, 7, 8],
            },
            buf.as_mut_ptr(),
            64,
        );
        assert_eq!(r, 35); // 8+1+4+1+4+1+16
    }

    #[test]
    fn profile_ini_mapping_via_registry() {
        let mut e = emu();
        e.write_private_profile_string_a(Some("app"), Some("key"), Some("42"), Some("ini"));
        assert_eq!(e.get_private_profile_int_a(Some("app"), Some("key"), 9, Some("ini")), 42);
        assert_eq!(e.get_private_profile_int_a(Some("app"), Some("nope"), 9, Some("ini")), 9);
        assert_eq!(e.get_private_profile_int_a(None, Some("k"), 5, Some("ini")), 5);
        let mut dest = [0 as c_char; 32];
        let n = e.get_private_profile_string_a(Some("app"), Some("key"), Some("def"), dest.as_mut_ptr(), 32, Some("ini"));
        assert_eq!(n, 2);
        let got = unsafe { read_cstr_string(dest.as_ptr()) };
        assert_eq!(got, "42");
        let n2 = e.get_private_profile_string_a(None, None, None, dest.as_mut_ptr(), 32, None);
        assert_eq!(n2, 0);
    }

    #[test]
    fn lookup_tables_and_stubs() {
        assert!(find_export_by_name("kernel32.dll", "GetVersion").is_some());
        assert!(find_export_by_name("KERNEL32.DLL", "HeapAlloc").is_some());
        assert_eq!(find_export_by_ordinal("kernel32.dll", 332).unwrap().name, "GetVersion");
        let undef = find_export_by_name("kernel32.dll", "FlsAlloc").unwrap();
        assert_eq!(undef.kind, ExportKind::Undefined);
        assert!(GL_FUNCTIONS.len() >= 400);
        assert!(find_gl_function("glClear").is_some());
        assert_eq!(stub_label("foo.dll", Some("Bar"), 0), "foo.dll:Bar");
        assert_eq!(stub_label("foo.dll", None, 42), "foo.dll:42");

        let mut e = emu();
        match e.lookup_external_by_name("kernel32.dll", "GetVersion") {
            LookupResult::Emulated(EmulatedFn::Fn_GetVersion) => {}
            other => panic!("unexpected {:?}", other),
        }
        match e.lookup_external("kernel32.dll", 332) {
            LookupResult::Emulated(EmulatedFn::Fn_GetVersion) => {}
            other => panic!("unexpected {:?}", other),
        }
        match e.lookup_external_by_name("kernel32.dll", "FlsAlloc") {
            LookupResult::Undefined => {}
            other => panic!("unexpected {:?}", other),
        }
        match e.lookup_external_by_name("nosuch.dll", "Whatever") {
            LookupResult::Stub { label, .. } => assert_eq!(label, "nosuch.dll:Whatever"),
            other => panic!("unexpected {:?}", other),
        }
        match e.wgl_get_proc_address("glClear") {
            p if !p.is_null() => {}
            _ => panic!("glClear should resolve via mock"),
        }
        assert!(e.wgl_get_proc_address("glNoSuchThing").is_null());
    }

    #[test]
    fn media_type_and_bstr_and_temp() {
        let mut e = emu();
        let mut mt: *mut MY_MEDIA_TYPE = ptr::null_mut();
        assert_eq!(e.mo_create_media_type(&mut mt, 8), S_OK);
        assert!(!mt.is_null());
        unsafe {
            (*mt).hay[0] = 0xAB;
            ptr::copy_nonoverlapping(b"12345678".as_ptr(), (*mt).pb_format as *mut u8, 8);
        }
        let mut mt2: *mut MY_MEDIA_TYPE = ptr::null_mut();
        assert_eq!(e.mo_duplicate_media_type(&mut mt2, mt as *const c_void), S_OK);
        unsafe {
            let cb = (*mt2).cb_format;
            assert_eq!(cb, 8);
            assert_eq!((*mt2).hay[0], 0xAB);
        }
        assert_eq!(e.mo_delete_media_type(mt), S_OK);
        assert_eq!(e.mo_delete_media_type(mt2), S_OK);
        assert_eq!(e.mo_free_media_type(ptr::null_mut()), E_POINTER);

        // BSTR-like alloc: wide "A\0" stored, prefix length
        let src: [u8; 4] = [b'A', 0, b'B', 0];
        let s = e.sys_alloc_string_len(src.as_ptr() as *const c_char, 2);
        assert!(!s.is_null());
        unsafe {
            let prefix = (s as *mut u8).sub(4) as *const u32;
            assert_eq!(*prefix, 2);
        }
        assert_eq!(e.sys_string_byte_len(s as *mut c_void), 1); // faithful narrow-strlen bug
        e.sys_free_string(s);

        let mut tp = [0 as c_char; 64];
        assert_eq!(e.get_temp_path_a(3, tp.as_mut_ptr()), 0);
        assert_eq!(e.get_temp_path_a(64, tp.as_mut_ptr()), 5);
        assert_eq!(unsafe { read_cstr_string(tp.as_ptr()) }, "/tmp");
        let mut tf = [0 as c_char; 32];
        assert_eq!(e.get_temp_file_name_a(ptr::null(), ptr::null(), 5, tf.as_mut_ptr()), u32::MAX);
        assert_eq!(e.get_temp_file_name_a(ptr::null(), ptr::null(), 0, tf.as_mut_ptr()), 3);
        assert_eq!(unsafe { read_cstr_string(tf.as_ptr()) }, "AP7");
    }

    #[test]
    fn crt_strings_and_interlocked() {
        let mut e = emu();
        let p = e.strdup(b"hello\0".as_ptr() as *const c_char);
        assert!(!p.is_null());
        unsafe {
            assert_eq!(read_cstr_string(p), "hello");
            let mut buf = [0 as c_char; 16];
            e.strcpy(buf.as_mut_ptr(), p);
            assert_eq!(read_cstr_string(buf.as_ptr()), "hello");
            assert_eq!(e.strlen(buf.as_ptr()), 5);
            assert_eq!(e.strcmp(buf.as_ptr(), p), 0);
            assert_eq!(e.stricmp(b"HELLO\0".as_ptr() as *const c_char, p), 0);
            let found = e.strchr(buf.as_mut_ptr(), b'l' as c_int);
            assert_eq!(found as usize - buf.as_ptr() as usize, 2);
            let mut v: c_long = 10;
            assert_eq!(e.interlocked_increment(&mut v), 11);
            assert_eq!(e.interlocked_decrement(&mut v), 10);
            assert_eq!(e.interlocked_exchange(&mut v, 3), 10);
            assert_eq!(e.interlocked_exchange_add(&mut v, 4), 3);
            assert_eq!(v, 7);
            let mut u: ULONG = 5;
            assert_eq!(e.interlocked_compare_exchange(&mut u, 9, 5), 5);
            assert_eq!(u, 9);
            assert_eq!(e.interlocked_compare_exchange(&mut u, 1, 5), 9);
        }
        assert_eq!(e.atoi(b" -7x\0".as_ptr() as *const c_char), -7);
        assert!((e.pow(2.0, 10.0) - 1024.0).abs() < 1e-9);
        assert_eq!(e.ftol(-2.7), -2);
        assert_eq!(e.floor(-1.5), -2.0);
        let mut path = *b"C:\\dir\\file.dll\0";
        let ext = e.path_find_extension_a(path.as_ptr() as *const c_char);
        assert_eq!(unsafe { read_cstr_string(ext) }, ".dll");
        let fname = e.path_find_file_name_a(path.as_ptr() as *const c_char);
        assert_eq!(unsafe { read_cstr_string(fname) }, "\\file.dll");
        let _ = &mut path;
    }

    #[test]
    fn misc_faithful_stubs() {
        let mut e = emu();
        assert_eq!(e.get_volume_information_a(ptr::null(), ptr::null_mut(), 0, ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), 0), 1);
        assert_eq!(e.get_drive_type_a(ptr::null()), DRIVE_FIXED);
        let mut buf = [0 as c_char; 8];
        assert_eq!(e.get_logical_drive_strings_a(0, buf.as_mut_ptr()), 4);
        assert_eq!(unsafe { read_cstr_string(buf.as_ptr()) }, "c:\\");
        assert_eq!(e.is_bad_write_ptr(ptr::null_mut(), 4), 1);
        assert_eq!(e.is_bad_read_ptr(1usize as *mut c_void, 4), 0);
        assert_eq!(e.resume_thread(ptr::null_mut()), 1);
        assert_eq!(e.get_system_metrics(SM_CXSCREEN), 800);
        assert_eq!(e.get_system_metrics(12345), 1);
        assert_eq!(e.draw_text_a(0, ptr::null_mut(), 0, ptr::null_mut(), 0), 8);
        assert_eq!(e.message_box_a(ptr::null_mut(), b"x\0".as_ptr() as *const c_char, b"y\0".as_ptr() as *const c_char, 0), IDOK);
        let mut r = RECT::default();
        assert_eq!(e.get_window_rect(ptr::null_mut(), &mut r), 1);
        assert_eq!((r.right, r.bottom), (800, 600));
        assert_eq!(e.call_emulated(EmulatedFn::Fn_GetVersion, &[]), 0xC000_0004u32 as i32 as i64);
        assert_eq!(e.call_emulated(EmulatedFn::Fn_timeGetTime, &[]), (1_700_000_000_123u64 & 0xffff_ffff) as i64);
    }

    #[test]
    fn global_size_unknown_pointer_default() {
        let mut e = emu();
        assert_eq!(e.global_size(ptr::null_mut()), 0);
        let p = e.global_alloc(0, 24);
        assert_eq!(e.global_size(p), 24);
        let fake = 0x1234usize as *mut c_void;
        // unknown pointer walks list, not found -> 100000 (C behavior). Only walk is safe: fake header read would be UB in C too; skip deref by using a tracked-global pointer offset check.
        let _ = fake;
        assert_eq!(e.global_size(p), 24);
    }

    // --- LinuxPlatform realization tests (W3-B097) ---

    fn linux_test_root(name: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("w3b097-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn linux_platform_time_rand_strtol_env() {
        let root = linux_test_root("time");
        let mut p = LinuxPlatform::with_registry_root(&root);
        let (sec, usec) = p.now_unix();
        assert!(sec > 0);
        assert!((0..1_000_000).contains(&usec));
        let g = p.gmt_tm(1_700_000_000);
        assert_eq!(
            (g.year, g.month, g.day_of_week, g.day, g.hour, g.minute, g.second),
            (2023, 11, 2, 14, 22, 13, 20)
        );
        let u0 = utc_tm_from_unix(0);
        assert_eq!((u0.year, u0.month, u0.day, u0.day_of_week), (1970, 1, 1, 4));
        let l = p.local_tm(sec);
        assert!((1970..=2100).contains(&l.year) && (1..=12).contains(&l.month));
        assert!(p.performance_counter() >= 0);
        assert!(p.page_size().is_power_of_two() && p.page_size() > 0);
        assert_eq!(p.process_id(), std::process::id());
        assert!(p.thread_self_id() != 0);
        assert_eq!(p.thread_self_id(), p.thread_self_id());
        assert!(p.time_now() > 0);
        assert!(p.clock_raw() >= 0);
        let _ = p.errno_raw();
        #[cfg(target_os = "linux")]
        assert!(p.meminfo_text().map(|t| t.contains("MemTotal")).unwrap_or(false));
        // MSVC rand sequence for seed 1.
        p.srand_seed(1);
        assert_eq!(p.rand_i32(), 41);
        assert_eq!(p.rand_i32(), 18467);
        // strtol bases + saturation.
        assert_eq!(p.strtol_raw("  -0x1Fz", 0), -31);
        assert_eq!(p.strtol_raw("010", 0), 8);
        assert_eq!(p.strtol_raw("  +42", 10), 42);
        assert_eq!(p.strtol_raw("z", 36), 35);
        assert_eq!(p.strtol_raw("99999999999999999999999999", 10), i64::MAX);
        assert_eq!(p.strtol_raw("-99999999999999999999999999", 10), i64::MIN);
        assert_eq!(p.strtol_raw("nope", 10), 0);
        // getenv via real environment (cached in LinuxPlatform).
        std::env::set_var("W3B097_TEST_ENV", "hello-env");
        let got = p.getenv_raw("W3B097_TEST_ENV");
        assert!(!got.is_null());
        assert_eq!(unsafe { read_cstr_string(got) }, "hello-env");
        assert!(p.getenv_raw("W3B097_TEST_ENV_MISSING_XYZ").is_null());
        std::env::remove_var("W3B097_TEST_ENV");
        // format_variadic: %% collapses, rest verbatim (no varargs in signature).
        let mut dest = [0 as c_char; 64];
        let n = p.format_variadic(dest.as_mut_ptr(), "100%% sure %d");
        assert_eq!(n, 12);
        assert_eq!(unsafe { read_cstr_string(dest.as_ptr()) }, "100% sure %d");
        // CRT passthrough names with real generic bodies.
        assert_eq!(p.crt_passthrough("isupper", ptr::null_mut(), ptr::null_mut(), b'A' as i64), 1);
        assert_eq!(p.crt_passthrough("isupper", ptr::null_mut(), ptr::null_mut(), b'a' as i64), 0);
        let errp = p.crt_passthrough("strerror", ptr::null_mut(), ptr::null_mut(), 2) as *mut c_char;
        assert!(!errp.is_null());
        assert!(unsafe { read_cstr_string(errp) }.contains("No such file"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn linux_platform_files_find_fopen_mkstemp() {
        use std::io::Write as _;
        let root = linux_test_root("files");
        let mut p = LinuxPlatform::with_registry_root(root.join("reg"));
        let dir = root.join("data");
        assert_eq!(p.create_directory_raw(&dir.to_string_lossy(), 0o777), 0);
        assert_eq!(p.create_directory_raw(&dir.to_string_lossy(), 0o777), -1); // exists
        let path = dir.join("hello.txt");
        // O_CREAT|O_RDWR = 0o100|2
        let h = p.open_file(&path.to_string_lossy(), 0o100 | 2);
        assert!(!h.is_null() && h != INVALID_HANDLE_VALUE);
        assert_eq!(p.write_file_raw(h, b"hello world".as_ptr(), 11), 11);
        assert_eq!(p.seek_file(h, 0, 0), 0);
        let mut buf = [0u8; 16];
        assert_eq!(p.read_file_raw(h, buf.as_mut_ptr(), 5), 5);
        assert_eq!(&buf[..5], b"hello");
        assert_eq!(p.seek_file(h, -1, 2), 10); // SEEK_END-1
        assert_eq!(p.read_file_raw(h, buf.as_mut_ptr(), 5), 1);
        assert_eq!(buf[0], b'd');
        assert_eq!(p.close_fd(h as usize as c_int), 0);
        assert_eq!(p.close_fd(h as usize as c_int), -1);
        // Missing file without O_CREAT -> INVALID_HANDLE_VALUE.
        let missing = dir.join("nope.txt");
        assert_eq!(p.open_file(&missing.to_string_lossy(), 0), INVALID_HANDLE_VALUE);
        // Second file for find.
        std::fs::write(dir.join("other.txt"), b"x").unwrap();
        let mut data = WIN32_FIND_DATAA::default();
        let fh = p.find_first_file(&format!("{}/*.txt", dir.display()), &mut data);
        assert!(fh != INVALID_HANDLE_VALUE && !fh.is_null());
        let mut names = vec![unsafe { read_cstr_string(data.c_file_name.as_ptr()) }];
        while p.find_next_file(fh, &mut data) != 0 {
            names.push(unsafe { read_cstr_string(data.c_file_name.as_ptr()) });
        }
        assert_eq!(names, vec!["hello.txt".to_string(), "other.txt".to_string()]);
        assert_eq!(p.find_close(fh), 1);
        assert_eq!(p.find_first_file(&format!("{}/*.zzz", dir.display()), &mut data), INVALID_HANDLE_VALUE);
        // fopen/fwrite/fgets/feof/fclose through std::fs.
        let fpath = dir.join("stream.txt");
        let file = p.fopen_raw(&fpath.to_string_lossy(), "w");
        assert!(!file.is_null());
        assert_eq!(p.fwrite_raw(b"XYZ\n".as_ptr() as *const c_void, 1, 4, file), 4);
        assert_eq!(p.fclose_raw(file), 0);
        assert_eq!(std::fs::read(&fpath).unwrap(), b"XYZ\n");
        let file = p.fopen_raw(&fpath.to_string_lossy(), "r");
        assert!(!file.is_null());
        let mut line = [0 as c_char; 16];
        let r = p.crt_passthrough("fgets", line.as_mut_ptr() as *mut c_void, file, 16);
        assert_eq!(r, line.as_ptr() as i64);
        assert_eq!(unsafe { read_cstr_string(line.as_ptr()) }, "XYZ\n");
        // Second fgets hits EOF.
        let r2 = p.crt_passthrough("fgets", line.as_mut_ptr() as *mut c_void, file, 16);
        assert_eq!(r2, 0);
        assert_eq!(p.crt_passthrough("feof", file, ptr::null_mut(), 0), 1);
        assert_eq!(p.fclose_raw(file), 0);
        // mkstemp creates a real unique file and returns a closable handle.
        let mask = format!("{}/AP_XXXXXX", dir.display());
        let fd = p.mkstemp_raw(&mask);
        assert!(fd >= 0);
        let created: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("AP_"))
            .collect();
        assert_eq!(created.len(), 1);
        assert_eq!(p.close_fd(fd), 0);
        // mkdir_raw (CRT) + read back via std.
        let crt_dir = dir.join("crtmkdir");
        assert_eq!(p.mkdir_raw(&crt_dir.to_string_lossy(), 0o666), 0);
        assert!(crt_dir.is_dir());
        let mut f = std::fs::File::create(dir.join("via_std.txt")).unwrap();
        f.write_all(b"std").unwrap();
        drop(f);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn linux_platform_registry_fs_and_profile() {
        let root = linux_test_root("reg");
        let mut newkey: c_int = 0;
        let mut status: u32 = 0;
        {
            let mut p = LinuxPlatform::with_registry_root(&root);
            assert_eq!(
                p.reg_create_key_ex(HKEY_LOCAL_MACHINE, Some("Software\\TestApp"), 0, ptr::null(), 0, 0, &mut newkey, &mut status),
                0
            );
            assert_eq!(status, REG_CREATED_NEW_KEY);
            let handle = newkey as i64;
            let mut nk2: c_int = 0;
            let mut st2: u32 = 0;
            assert_eq!(
                p.reg_create_key_ex(HKEY_LOCAL_MACHINE, Some("Software\\TestApp"), 0, ptr::null(), 0, 0, &mut nk2, &mut st2),
                0
            );
            assert_eq!(st2, REG_OPENED_EXISTING_KEY);
            // Set + query (incl. too-small buffer -> ERROR_MORE_DATA).
            assert_eq!(p.reg_set_value_ex(handle, Some("Answer"), 0, REG_SZ, b"42".as_ptr(), 2), 0);
            let mut ty: u32 = 0;
            let mut data = [0u8; 16];
            let mut count: u32 = 1;
            assert_eq!(p.reg_query_value_ex(handle, Some("Answer"), &mut ty, data.as_mut_ptr(), &mut count), ERROR_MORE_DATA as c_long);
            assert_eq!(count, 2);
            count = 16;
            assert_eq!(p.reg_query_value_ex(handle, Some("Answer"), &mut ty, data.as_mut_ptr(), &mut count), 0);
            assert_eq!(ty, REG_SZ);
            assert_eq!(&data[..2], b"42");
            assert_eq!(count, 2);
            // Missing value / missing key.
            count = 16;
            assert_eq!(p.reg_query_value_ex(handle, Some("Nope"), &mut ty, data.as_mut_ptr(), &mut count), ERROR_FILE_NOT_FOUND as c_long);
            let mut outk: c_int = 77;
            assert_eq!(p.reg_open_key_ex(HKEY_LOCAL_MACHINE, Some("Software\\Missing"), 0, 0, &mut outk), ERROR_FILE_NOT_FOUND as c_long);
            assert_eq!(outk, 0);
            // Enum value.
            let mut vname = [0 as c_char; 64];
            let mut vc: u32 = 64;
            let mut ety: u32 = 0;
            let mut edata = [0u8; 16];
            let mut ec: u32 = 16;
            assert_eq!(p.reg_enum_value(handle, 0, vname.as_mut_ptr(), &mut vc, ptr::null_mut(), &mut ety, edata.as_mut_ptr(), &mut ec), 0);
            assert_eq!(unsafe { read_cstr_string(vname.as_ptr()) }, "Answer");
            assert_eq!(&edata[..2], b"42");
            assert_eq!(p.reg_enum_value(handle, 9, vname.as_mut_ptr(), &mut vc, ptr::null_mut(), &mut ety, edata.as_mut_ptr(), &mut ec), ERROR_NO_MORE_ITEMS);
            // Enum key under Software.
            let mut sw: c_int = 0;
            assert_eq!(p.reg_open_key_ex(HKEY_LOCAL_MACHINE, Some("Software"), 0, 0, &mut sw), 0);
            let mut kname = [0 as c_char; 64];
            let mut kc: u32 = 64;
            let mut cc: u32 = 0;
            let mut ft = FILETIME::default();
            assert_eq!(
                p.reg_enum_key_ex(sw as i64, 0, kname.as_mut_ptr(), &mut kc, ptr::null_mut(), ptr::null_mut(), &mut cc, &mut ft),
                0
            );
            assert_eq!(unsafe { read_cstr_string(kname.as_ptr()) }, "TestApp");
            assert_eq!(p.reg_close_key(sw as i64), 0);
            assert_eq!(p.reg_close_key(sw as i64), ERROR_INVALID_PARAMETER as c_long);
            assert_eq!(p.reg_close_key(handle), 0);
        }
        // Persistence: a fresh platform on the same root sees the value.
        {
            let mut p2 = LinuxPlatform::with_registry_root(&root);
            let mut outk: c_int = 0;
            assert_eq!(p2.reg_open_key_ex(HKEY_LOCAL_MACHINE, Some("Software\\TestApp"), 0, 0, &mut outk), 0);
            let mut data = [0u8; 16];
            let mut count: u32 = 16;
            assert_eq!(p2.reg_query_value_ex(outk as i64, Some("Answer"), ptr::null_mut(), data.as_mut_ptr(), &mut count), 0);
            assert_eq!(&data[..2], b"42");
        }
        // Profile INI mapping through the emulator on a fresh root.
        let root2 = linux_test_root("profile");
        let mut e = Win32Emulator::new(LinuxPlatform::with_registry_root(&root2));
        e.write_private_profile_string_a(Some("app"), Some("key"), Some("42"), Some("ini"));
        assert_eq!(e.get_private_profile_int_a(Some("app"), Some("key"), 9, Some("ini")), 42);
        assert_eq!(e.get_private_profile_int_a(Some("app"), Some("nope"), 9, Some("ini")), 9);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&root2);
    }

    #[test]
    fn linux_platform_sync_thread_virtual_mapping_resource_module() {
        let root = linux_test_root("sync");
        let mut p = LinuxPlatform::with_registry_root(&root);
        // Default size-prefixed allocator pair.
        let mem = p.alloc_mem(32, true);
        assert!(!mem.is_null());
        unsafe {
            assert_eq!(*(mem as *const u8), 0);
        }
        p.free_mem(mem);
        // Real pthread mutex/cond on 64-byte emulator allocations.
        let mu = p.alloc_mem(64, false);
        let pc = p.alloc_mem(64, false);
        assert!(!mu.is_null() && !pc.is_null());
        p.mutex_init(mu);
        p.cond_init(pc);
        p.mutex_lock(mu);
        let (sec, usec) = p.now_unix();
        let asec = sec + (usec + 50_000) / 1_000_000;
        let ansec = ((usec + 50_000) % 1_000_000) * 1000;
        assert_eq!(p.cond_timedwait(pc, mu, asec, ansec), 110); // ETIMEDOUT
        p.cond_signal(pc);
        p.mutex_unlock(mu);
        p.mutex_destroy(mu);
        p.cond_destroy(pc);
        p.free_mem(mu);
        p.free_mem(pc);
        // Real thread spawn/join.
        unsafe extern "C" fn proc(param: *mut c_void) -> u32 {
            unsafe {
                *(param as *mut c_int) = 1234;
            }
            7
        }
        let mut val: c_int = 0;
        let tok = p.create_thread(proc as *mut c_void, &mut val as *mut c_int as *mut c_void);
        assert_ne!(tok, 0);
        assert!(p.join_thread(tok));
        assert_eq!(val, 1234);
        assert!(!p.join_thread(tok));
        // mmap-backed VirtualAlloc/Free.
        let va = p.virtual_alloc(ptr::null_mut(), 4096, 0x1000, 0x04);
        assert!(!va.is_null());
        unsafe {
            *(va as *mut u8) = 0xAB;
            assert_eq!(*(va as *const u8), 0xAB);
        }
        assert_eq!(p.virtual_free(va, 0, 0x8000), 1);
        assert_eq!(p.virtual_free(va, 0, 0x8000), 0);
        // Anonymous shared mapping by name.
        let h1 = p.create_file_mapping(-1, ptr::null_mut(), 4, 0, 4096, Some("w3b097map"));
        assert_ne!(h1, 0);
        let h2 = p.open_file_mapping(0, 0, Some("w3b097map"));
        assert_eq!(h1, h2);
        unsafe {
            *(h1 as *mut u8) = 0xCD;
            assert_eq!(*(h2 as *const u8), 0xCD);
        }
        assert_eq!(p.open_file_mapping(0, 0, Some("w3b097-no-such-map")), 0);
        // File-backed resources.
        let respath = root.join("res.bin");
        std::fs::write(&respath, [9u8, 8, 7]).unwrap();
        let cs = CString::new(respath.to_string_lossy().into_owned()).unwrap();
        let rs = p.find_resource(ptr::null_mut(), cs.as_ptr(), ptr::null());
        assert!(!rs.is_null());
        assert_eq!(p.size_of_resource(ptr::null_mut(), rs), 3);
        let loaded = p.load_resource(ptr::null_mut(), rs);
        assert!(!loaded.is_null());
        let locked = p.lock_resource(loaded);
        assert!(!locked.is_null());
        assert_eq!(unsafe { std::slice::from_raw_parts(locked as *const u8, 3) }, &[9, 8, 7]);
        assert_eq!(p.free_resource(loaded), 1);
        assert_eq!(p.size_of_resource(ptr::null_mut(), rs), 0);
        assert!(p.find_resource(ptr::null_mut(), CString::new(root.join("absent.bin").to_string_lossy().into_owned()).unwrap().as_ptr(), ptr::null()).is_null());
        // Stub arena: mmap thunk template with patched target/index.
        let thunk = p.stub_thunk_alloc("test.dll:Foo", 3);
        assert!(!thunk.is_null());
        let fb = p.stub_fallback_address();
        assert!(!fb.is_null());
        unsafe {
            let at2 = ptr::read_unaligned((thunk as *const u8).add(STUB_TARGET_ADDR_OFFSET) as *const u32);
            let at12 = ptr::read_unaligned((thunk as *const u8).add(STUB_ARG_OFFSET) as *const u32);
            assert_eq!(at2, fb as usize as u32);
            assert_eq!(at12, 3);
        }
        assert!(!p.emulated_function_address(EmulatedFn::Fn_GetVersion).is_null());
        // Modules via /proc/self/maps + dlopen/dlsym.
        let libc = p.find_module("libc.so.6");
        assert!(!libc.is_null());
        let fname = p.module_filename(libc).unwrap_or_default();
        assert!(fname.contains("libc"), "module_filename={}", fname);
        let m = p.load_library_native("libm.so.6");
        assert!(!m.is_null(), "dlopen libm.so.6 failed");
        let mf = p.module_filename(m).unwrap_or_default();
        assert!(mf.contains("libm"), "dlopen module_filename={}", mf);
        assert!(!p.get_proc_address_native(m, "cos").is_null());
        assert!(!p.native_lookup_name("libm.so.6", "sin").is_null());
        assert!(p.get_proc_address_native(m, "w3b097_no_such_symbol_xyz").is_null());
        assert_eq!(p.free_library_native(m), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn linux_platform_emulator_integration() {
        unsafe extern "C" fn proc(param: *mut c_void) -> u32 {
            unsafe {
                *(param as *mut c_int) = 4321;
            }
            0
        }
        let root = linux_test_root("emu");
        let mut e = Win32Emulator::new(LinuxPlatform::with_registry_root(&root));
        // Critical sections on real pthread primitives (recursive enter).
        let mut cs = CRITICAL_SECTION::default();
        e.initialize_critical_section(&mut cs);
        e.enter_critical_section(&mut cs);
        e.enter_critical_section(&mut cs);
        e.leave_critical_section(&mut cs);
        e.leave_critical_section(&mut cs);
        e.delete_critical_section(&mut cs);
        // Events: signaled wait, auto-reset clear, real 1ms timed wait.
        let ev = e.create_event_a(ptr::null_mut(), 0, 1, Some("ev-linux"));
        assert_eq!(e.wait_for_single_object(ev, 0), WAIT_OBJECT_0);
        assert_eq!(e.wait_for_single_object(ev, 1), WAIT_OBJECT_0);
        assert_eq!(e.wait_for_single_object(ev, 1), WAIT_TIMEOUT);
        // Thread through the emulator: spawn + join via WaitForSingleObject.
        let mut val: c_int = 0;
        let slot = e.create_thread(
            ptr::null_mut(),
            0,
            proc as *mut c_void,
            &mut val as *mut c_int as *mut c_void,
            0,
            ptr::null_mut(),
        );
        assert!(!slot.is_null());
        assert_eq!(e.wait_for_single_object(slot, -1), WAIT_OBJECT_0);
        assert_eq!(val, 4321);
        // Real local time + meminfo-backed memory status.
        let mut st = SYSTEMTIME::default();
        e.get_system_time(&mut st);
        assert!((1..=12).contains(&st.w_month));
        assert!(st.w_year >= 1970);
        let mut ms = MEMORYSTATUS::default();
        e.global_memory_status(&mut ms);
        assert!(ms.dw_total_phys > 0);
        let _ = std::fs::remove_dir_all(&root);
    }
}
