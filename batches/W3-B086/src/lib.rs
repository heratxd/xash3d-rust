//! Порт `xash3d/loader/ext.c` (593 строки) + `ext.h` (19 строк) —
//! Winelib-расширения (стабы Wine-модуля из MPlayer loader).
//!
//! Чистая логика перенесена по-настоящему (safe slice-ядра + C-указательные
//! обёртки с теми же именами):
//! - `dbg_header_*`/`dbg_vprintf` — всегда 0, как в C;
//! - `GetProcessHeap` (=1), `GetLastError`/`SetLastError` (глобальный atomic);
//! - строки: `lstrcmpiA` (strcasecmp), `lstrcpynA` (strncpy с NUL-padding),
//!   `lstrlenA`/`lstrlenW`, `lstrcpynWtoA`, `wcsnicmp` (та же проверка
//!   `0xff00`/toupper по младшему байту), `IsBadReadPtr`;
//! - копии строк в куче: ядра `heap_strdup_*_core` (знаковое расширение
//!   `char`→`short`/`WCHAR` сохранено), указательные варианты — через trait;
//! - конверсии: `WideCharToMultiByte`/`MultiByteToWideChar` (srclen=-1
//!   считает длину включая NUL, destlen=0 возвращает srclen и не трогает
//!   used_defch, усечение/расширение младшего байта);
//! - реестры `CreateFileMappingA`/`UnmapViewOfFile`/`OpenFileMappingA` и
//!   `VirtualAlloc`/`VirtualFree` ([`ExtState`]): исходные обходы списков
//!   сохранены, включая баги — `UnmapViewOfFile` ищет только хвост
//!   (`fm` указывает на tail, далее `p->next` пуст) и возвращает результат
//!   `munmap` (0 при успехе), `VirtualFree` возвращает 0 при успехе и -1
//!   если не найдено, закоммит ранее зарезервированного участка не меняет
//!   его state; `VirtualAlloc` готовит адрес/размер чистой функцией
//!   [`virtual_alloc_adjust`];
//! - `FILE_dommap`/`FILE_munmap`: fallback при ENOEXEC/EINVAL (анонимный
//!   mmap + read + lseek-восстановление + mprotect) воспроизведён 1-в-1.
//!
//! OS/Win32-вызовы — за локальным трейтом [`Win32ExtOs`]: `heap_alloc`,
//! `heap_free`, `read`, `mmap_anon`, `mmap`, `munmap`, `mprotect`, `lseek`,
//! `page_size`, `last_errno`, `set_errno`. На unix ([`cfg(unix)`]) есть
//! настоящая реализация `LinuxOs` поверх libc без внешних крейтов
//! (extern "C": malloc/calloc/realloc/free, read, mmap/munmap/mprotect с
//! MAP_ANON, lseek, getpagesize/sysconf, errno через `__errno_location`).
//! Методы трейта по умолчанию и [`UnimplementedOs`] ошибок-возвращающие
//! заглушки (null/`MAP_FAILED`/-1) — без паник. Свободные C-обёртки
//! (`HeapAlloc`, `ReadFile`, `FILE_dommap`, `CreateFileMappingA`, …) на unix
//! делегируют в `LinuxOs`, на прочих платформах — в `UnimplementedOs`;
//! варианты `*_os` принимают `&impl Win32ExtOs` (методы [`ExtState`] — то же).
//! `ldr__vprintf`/`__vprintf` печатают через `print!` (аналог `vprintf`)
//! и возвращают 0.
//!
//! Минимальные типы из `wine/windef.h`/`winbase.h` объявлены локально и
//! помечены dedup; остальные константы (PAGE_*, PROT_*, MAP_*, MEM_*,
//! errno-type значения Linux) — тоже dedup.
//!
//! Отклонения ради безопасности (в C — UB/краш): null-указатели в строковых
//! функциях дают 0/null/пустой результат вместо разыменования; safe-ядра
//! клампят длины слайсов; `mapping_size` у `VirtAlloc` — `usize` вместо
//! C `int` (арифметика 64-бит).

#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::cell::RefCell;
use std::ffi::{c_char, c_void, CStr};
use std::sync::atomic::{AtomicU32, Ordering};

// ---- минимальные типы (dedup: wine/windef.h, wine/winbase.h) ----

/// C: `typedef unsigned long DWORD`.
pub type DWORD = u32;
/// C: `typedef unsigned int UINT`.
pub type UINT = u32;
/// C: `typedef int INT`.
pub type INT = i32;
/// C: `typedef int WIN_BOOL`.
pub type WIN_BOOL = i32;
/// C: `typedef void* HANDLE`.
pub type HANDLE = *mut c_void;
/// C: `typedef void* LPVOID`.
pub type LPVOID = *mut c_void;
/// C: `typedef const void* LPCVOID`.
pub type LPCVOID = *const c_void;
/// C: `typedef char* LPSTR`.
pub type LPSTR = *mut c_char;
/// C: `typedef const char* LPCSTR`.
pub type LPCSTR = *const c_char;
/// C: `typedef unsigned short WCHAR`.
pub type WCHAR = u16;
/// C: `typedef WCHAR* LPWSTR`.
pub type LPWSTR = *mut WCHAR;
/// C: `typedef const WCHAR* LPCWSTR`.
pub type LPCWSTR = *const WCHAR;
/// C: `typedef DWORD* LPDWORD`.
pub type LPDWORD = *mut DWORD;
/// C: `typedef size_t SIZE_T`.
pub type SIZE_T = usize;
/// C: `typedef struct _SECURITY_ATTRIBUTES* LPSECURITY_ATTRIBUTES` (dedup, не используется телом).
pub type LPSECURITY_ATTRIBUTES = *mut c_void;
/// C: `typedef struct _OVERLAPPED* LPOVERLAPPED` (dedup, не используется телом).
pub type LPOVERLAPPED = *mut c_void;

// ---- константы (dedup) ----

/// C: `PAGE_NOACCESS`.
pub const PAGE_NOACCESS: DWORD = 0x01;
/// C: `PAGE_READONLY`.
pub const PAGE_READONLY: DWORD = 0x02;
/// C: `PAGE_READWRITE`.
pub const PAGE_READWRITE: DWORD = 0x04;
/// C: `PAGE_WRITECOPY`.
pub const PAGE_WRITECOPY: DWORD = 0x08;
/// C: `PAGE_EXECUTE`.
pub const PAGE_EXECUTE: DWORD = 0x10;
/// C: `PAGE_EXECUTE_READ`.
pub const PAGE_EXECUTE_READ: DWORD = 0x20;
/// C: `PAGE_EXECUTE_READWRITE`.
pub const PAGE_EXECUTE_READWRITE: DWORD = 0x40;
/// C: `PAGE_EXECUTE_WRITECOPY`.
pub const PAGE_EXECUTE_WRITECOPY: DWORD = 0x80;
/// C: `PAGE_GUARD`.
pub const PAGE_GUARD: DWORD = 0x100;
/// C: `PAGE_NOCACHE`.
pub const PAGE_NOCACHE: DWORD = 0x200;

/// C: `MEM_COMMIT` (ext.c).
pub const MEM_COMMIT: DWORD = 0x0000_1000;
/// C: `MEM_RESERVE` (ext.c).
pub const MEM_RESERVE: DWORD = 0x0000_2000;

/// C: литерал `0x8` в `HeapAlloc` = `HEAP_ZERO_MEMORY` (winbase.h, dedup).
pub const HEAP_ZERO_MEMORY: DWORD = 0x8;

/// Linux `PROT_READ` (dedup).
pub const PROT_READ: i32 = 0x1;
/// Linux `PROT_WRITE` (dedup).
pub const PROT_WRITE: i32 = 0x2;
/// Linux `PROT_EXEC` (dedup; в ext.c только поименован через mmap-вызовы).
pub const PROT_EXEC: i32 = 0x4;
/// Linux `MAP_SHARED` (dedup).
pub const MAP_SHARED: i32 = 0x01;
/// Linux `MAP_PRIVATE` (dedup).
pub const MAP_PRIVATE: i32 = 0x02;
/// Linux `MAP_ANONYMOUS` (`MAP_ANON`, asm-generic/mman-*: 0x20, dedup).
pub const MAP_ANONYMOUS: i32 = 0x20;
/// То же, что [`MAP_ANONYMOUS`] (имя из sys/mman.h).
pub const MAP_ANON: i32 = MAP_ANONYMOUS;
/// `MAP_FAILED` = `(LPVOID)-1`.
pub const MAP_FAILED: LPVOID = (-1isize) as LPVOID;

/// Linux `SEEK_SET` (dedup).
pub const SEEK_SET: i32 = 0;
/// Linux `SEEK_CUR` (dedup).
pub const SEEK_CUR: i32 = 1;
/// Linux `SEEK_END` (dedup).
pub const SEEK_END: i32 = 2;

/// Linux `ENOEXEC` (dedup).
pub const ENOEXEC: i32 = 8;
/// Linux `EINVAL` (dedup).
pub const EINVAL: i32 = 22;

// ---- OS-абстракция: Win32/libc вызовы за трейтом ----

/// OS/Win32-вызовы, нужные `ext.c`. Значения по умолчанию — заглушки,
/// возвращающие ошибки (null/`MAP_FAILED`/-1), без паник: их использует
/// [`UnimplementedOs`] (non-unix свободные обёртки). Настоящая реализация —
/// `LinuxOs` (`#[cfg(unix)]`, сисколы через extern "C" libc).
pub trait Win32ExtOs {
    /// C: `malloc(size)` / `calloc(size,1)` из `HeapAlloc`.
    fn heap_alloc(&self, _size: DWORD, _zero: bool) -> LPVOID {
        std::ptr::null_mut()
    }
    /// C: `free(mem)` из `HeapFree`. Заглушка ничего не делает (утечка).
    fn heap_free(&self, _mem: LPVOID) {}
    /// C: `read(handle, mem, size)`; результат как `ssize_t`, обрезанный в `i32` (-1 при ошибке).
    fn read(&self, _handle: HANDLE, _mem: LPVOID, _size: DWORD) -> i32 {
        -1
    }
    /// C: `mmap_anon(start, size, prot, flags, offset)`.
    fn mmap_anon(&self, _start: LPVOID, _size: DWORD, _prot: i32, _flags: i32, _offset: DWORD) -> LPVOID {
        MAP_FAILED
    }
    /// C: `mmap(start, size, prot, flags, fd, offset)`.
    fn mmap(&self, _start: LPVOID, _size: DWORD, _prot: i32, _flags: i32, _fd: i32, _offset: DWORD) -> LPVOID {
        MAP_FAILED
    }
    /// C: `munmap(start, size)`; 0 при успехе, -1 при ошибке.
    fn munmap(&self, _start: LPVOID, _size: DWORD) -> i32 {
        -1
    }
    /// C: `mprotect(addr, size, prot)`; 0 при успехе, -1 при ошибке.
    fn mprotect(&self, _addr: LPVOID, _size: DWORD, _prot: i32) -> i32 {
        -1
    }
    /// C: `lseek(fd, offset, whence)`; -1 при ошибке.
    fn lseek(&self, _fd: i32, _offset: i32, _whence: i32) -> i32 {
        -1
    }
    /// C: `sysconf(_SC_PAGESIZE)` из `VirtualAlloc`.
    /// Заглушка: типичные 4096 (реальная реализация узнаёт настоящую).
    fn page_size(&self) -> usize {
        4096
    }
    /// C: `errno` при ошибке mmap (проверки ENOEXEC/EINVAL в `FILE_dommap`).
    fn last_errno(&self) -> i32 {
        0
    }
    /// C: `errno = EINVAL` в `VirtualAlloc`.
    fn set_errno(&self, _errno: i32) {}
}

// Сисколы libc как есть (glibc/musl Linux): без внешнего крейта libc.
// `off_t` = i64 на 64-битных таргетах, i32 на 32-битных; `size_t = usize`,
// `ssize_t = isize`, `long = isize`.
// `realloc`/`pread` в трейтовом контракте нет (HeapAlloc пользовался только
// malloc/calloc; FILE_dommap двигает позицию через lseek+read, как в C) —
// они вынесены inherent-хелперами на LinuxOs, форма трейта не изменена.
#[cfg(unix)]
#[cfg(target_pointer_width = "64")]
type OffT = i64;
#[cfg(unix)]
#[cfg(not(target_pointer_width = "64"))]
type OffT = i32;

#[cfg(unix)]
extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn calloc(nmemb: usize, size: usize) -> *mut c_void;
    fn realloc(ptr: *mut c_void, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
    fn read(fd: i32, buf: *mut c_void, count: usize) -> isize;
    fn pread(fd: i32, buf: *mut c_void, count: usize, offset: OffT) -> isize;
    fn mmap(addr: *mut c_void, length: usize, prot: i32, flags: i32, fd: i32, offset: OffT) -> *mut c_void;
    fn munmap(addr: *mut c_void, length: usize) -> i32;
    fn mprotect(addr: *mut c_void, length: usize, prot: i32) -> i32;
    fn lseek(fd: i32, offset: OffT, whence: i32) -> OffT;
    fn sysconf(name: i32) -> isize;
    fn getpagesize() -> i32;
    fn __errno_location() -> *mut i32;
}

/// glibc `_SC_PAGESIZE` (fallback, если getpagesize не дал >0).
#[cfg(unix)]
const SC_PAGESIZE: i32 = 30;

/// Настоящая Linux-реализация [`Win32ExtOs`] поверх libc (только unix).
/// Stateless unit-struct: все вызовы потокобезопасны (errno — TLS libc).
#[cfg(unix)]
pub struct LinuxOs;

#[cfg(unix)]
#[allow(clippy::not_unsafe_ptr_arg_deref)] // контракт трейта/C: указатели валидны у вызывающего
impl LinuxOs {
    /// Пустой конструктор (структура stateless).
    pub const fn new() -> Self {
        LinuxOs
    }

    /// `realloc(mem, size)` напрямую (в трейтовом `Win32ExtOs` realloc нет —
    /// HeapAlloc в C пользовался только malloc/calloc).
    pub fn heap_realloc(&self, mem: LPVOID, size: DWORD) -> LPVOID {
        // SAFETY: mem — блок из heap_alloc либо null (realloc тогда = malloc).
        unsafe { realloc(mem, size as usize) }
    }

    /// `pread(fd, mem, size, offset)` напрямую (в трейтовом `Win32ExtOs`
    /// pread нет: путь FILE_dommap двигает позицию через lseek+read, как в C).
    /// Результат обрезан в i32 (-1 при ошибке), позиция fd не меняется.
    pub fn pread(&self, fd: i32, mem: LPVOID, size: DWORD, offset: OffT) -> i32 {
        // SAFETY: вызывающий гарантирует буфер mem на size байт.
        unsafe { pread(fd, mem, size as usize, offset) as i32 }
    }
}

#[cfg(unix)]
impl Default for LinuxOs {
    fn default() -> Self {
        LinuxOs::new()
    }
}

#[cfg(unix)]
#[allow(clippy::not_unsafe_ptr_arg_deref)] // контракт трейта/C: указатели валидны у вызывающего
impl Win32ExtOs for LinuxOs {
    fn heap_alloc(&self, size: DWORD, zero: bool) -> LPVOID {
        // SAFETY: size — plain usize; результат libc malloc/calloc либо
        // валидный блок (размером не меньше запрошенного), либо null.
        unsafe {
            if zero {
                calloc(size as usize, 1)
            } else {
                malloc(size as usize)
            }
        }
    }

    fn heap_free(&self, mem: LPVOID) {
        if !mem.is_null() {
            // SAFETY: mem обязан быть блоком из heap_alloc/malloc (HeapFree-контракт C).
            unsafe { free(mem) };
        }
    }

    fn read(&self, handle: HANDLE, mem: LPVOID, size: DWORD) -> i32 {
        let fd = handle as usize as i32;
        // SAFETY: вызывающий гарантирует буфер mem на size байт (контракт ReadFile);
        // результат ssize_t обрезается в i32, как в порту (−1 при ошибке).
        unsafe { read(fd, mem, size as usize) as i32 }
    }

    fn mmap_anon(&self, start: LPVOID, size: DWORD, prot: i32, flags: i32, offset: DWORD) -> LPVOID {
        // SAFETY: голый mmap(2); fd=-1, флаги дополнены MAP_ANONYMOUS.
        unsafe { mmap(start, size as usize, prot, flags | MAP_ANONYMOUS, -1, offset as OffT) }
    }

    fn mmap(&self, start: LPVOID, size: DWORD, prot: i32, flags: i32, fd: i32, offset: DWORD) -> LPVOID {
        // SAFETY: голый mmap(2) по fd вызывающего; off_t из DWORD нуль-расширен.
        unsafe { mmap(start, size as usize, prot, flags, fd, offset as OffT) }
    }

    fn munmap(&self, start: LPVOID, size: DWORD) -> i32 {
        // SAFETY: munmap(2) по диапазону вызывающего (ошибки — −1/EINVAL ядром).
        unsafe { munmap(start, size as usize) }
    }

    fn mprotect(&self, addr: LPVOID, size: DWORD, prot: i32) -> i32 {
        // SAFETY: mprotect(2) по диапазону вызывающего.
        unsafe { mprotect(addr, size as usize, prot) }
    }

    fn lseek(&self, fd: i32, offset: i32, whence: i32) -> i32 {
        // SAFETY: lseek(2); off_t из знакового i32, результат обрезан в i32 как в порту.
        unsafe { lseek(fd, offset as OffT, whence) as i32 }
    }

    fn page_size(&self) -> usize {
        // SAFETY: getpagesize/sysconf без указателей; фолбэк 4096 при ≤0.
        unsafe {
            let ps = getpagesize();
            if ps > 0 {
                return ps as usize;
            }
            let ps = sysconf(SC_PAGESIZE);
            if ps > 0 {
                ps as usize
            } else {
                4096
            }
        }
    }

    fn last_errno(&self) -> i32 {
        // SAFETY: __errno_location() в glibc/musl всегда возвращает валидный TLS-указатель.
        unsafe {
            let p = __errno_location();
            if p.is_null() {
                0
            } else {
                *p
            }
        }
    }

    fn set_errno(&self, errno: i32) {
        // SAFETY: запись в TLS errno текущего потока.
        unsafe {
            let p = __errno_location();
            if !p.is_null() {
                *p = errno;
            }
        }
    }
}

/// Заглушка: OS-вызовы возвращают ошибки трейта по умолчанию (null/
/// `MAP_FAILED`/-1), без паник. На non-unix — реализация свободных обёрток.
pub struct UnimplementedOs;

impl Win32ExtOs for UnimplementedOs {}

/// OS по умолчанию для свободных C-обёрток: на unix — настоящая `LinuxOs`,
/// иначе — [`UnimplementedOs`].
#[cfg(unix)]
fn default_ext_os() -> LinuxOs {
    LinuxOs
}
#[cfg(not(unix))]
fn default_ext_os() -> UnimplementedOs {
    UnimplementedOs
}

// ---- отладочные стабы ----

/// C: `dbg_header_err` — всегда 0.
pub fn dbg_header_err(_dbg_channel: &str, _func: &str) -> i32 {
    0
}
/// C: `dbg_header_warn` — всегда 0.
pub fn dbg_header_warn(_dbg_channel: &str, _func: &str) -> i32 {
    0
}
/// C: `dbg_header_fixme` — всегда 0.
pub fn dbg_header_fixme(_dbg_channel: &str, _func: &str) -> i32 {
    0
}
/// C: `dbg_header_trace` — всегда 0.
pub fn dbg_header_trace(_dbg_channel: &str, _func: &str) -> i32 {
    0
}
/// C: `dbg_vprintf(format, va_list)` — всегда 0, аргументы игнорируются.
pub fn dbg_vprintf(_format: &str, _args: std::fmt::Arguments) -> i32 {
    0
}
/// C: `ldr__vprintf(format, ...)` — `vprintf` + возврат 0.
/// В Rust формат-строка с аргументами приходит одним [`std::fmt::Arguments`].
pub fn ldr__vprintf(args: std::fmt::Arguments) -> i32 {
    print!("{}", args);
    0
}
/// C: `__vprintf` из `ext.h` (в .c определена как `ldr__vprintf`; в C имя из
/// заголовка нигде не определено — здесь обе формы ведут в одну функцию).
pub fn __vprintf(args: std::fmt::Arguments) -> i32 {
    ldr__vprintf(args)
}

// ---- куча / last error ----

/// C: `GetProcessHeap()` — всегда `(HANDLE)1`.
pub fn GetProcessHeap() -> HANDLE {
    1 as HANDLE
}

/// C: `static int last_error` (общий для потока в оригинале — глобал).
static LAST_ERROR: AtomicU32 = AtomicU32::new(0);

/// C: `GetLastError()`.
pub fn GetLastError() -> DWORD {
    LAST_ERROR.load(Ordering::Relaxed)
}

/// C: `SetLastError(error)`.
pub fn SetLastError(error: DWORD) {
    LAST_ERROR.store(error, Ordering::Relaxed);
}

/// C: `HeapAlloc` с явной OS-реализацией: `(flags & 0x8) ? calloc : malloc`;
/// `heap` в C игнорируется.
pub fn heap_alloc_os<O: Win32ExtOs>(os: &O, _heap: HANDLE, flags: DWORD, size: DWORD) -> LPVOID {
    os.heap_alloc(size, flags & HEAP_ZERO_MEMORY != 0)
}

/// C: `HeapAlloc(heap, flags, size)` (без явного OS: LinuxOs на unix, заглушка иначе).
pub fn HeapAlloc(heap: HANDLE, flags: DWORD, size: DWORD) -> LPVOID {
    heap_alloc_os(&default_ext_os(), heap, flags, size)
}

/// C: `HeapFree` с явной OS-реализацией: `free(mem)`, возврат 1.
pub fn heap_free_os<O: Win32ExtOs>(os: &O, _heap: HANDLE, _flags: DWORD, mem: LPVOID) -> WIN_BOOL {
    os.heap_free(mem);
    1
}

/// C: `HeapFree(heap, flags, mem)` (без явного OS: LinuxOs на unix, заглушка иначе).
pub fn HeapFree(heap: HANDLE, flags: DWORD, mem: LPVOID) -> WIN_BOOL {
    heap_free_os(&default_ext_os(), heap, flags, mem)
}

/// C: `ReadFile(handle, mem, size, result, flags)` с явной OS-реализацией:
/// `*result = read(...)`, возврат `*result` как WIN_BOOL (при -1 — огромная
/// DWORD и ненулевой возврат, как в C); `flags` игнорируется.
pub fn read_file_os<O: Win32ExtOs>(
    os: &O,
    handle: HANDLE,
    mem: LPVOID,
    size: DWORD,
    result: &mut DWORD,
    _flags: LPOVERLAPPED,
) -> WIN_BOOL {
    *result = os.read(handle, mem, size) as DWORD;
    *result as WIN_BOOL
}

/// C: `ReadFile(...)` (без явного OS: LinuxOs на unix, заглушка иначе); guard: null `result` → 0 (в C краш).
#[allow(clippy::not_unsafe_ptr_arg_deref)] // C-контракт: указатели валидны у вызывающего
pub fn ReadFile(handle: HANDLE, mem: LPVOID, size: DWORD, result: LPDWORD, flags: LPOVERLAPPED) -> WIN_BOOL {
    if result.is_null() {
        return 0;
    }
    read_file_os(&default_ext_os(), handle, mem, size, unsafe { &mut *result }, flags)
}

// ---- строковые ядра (safe) ----

fn fold_ascii_upper(b: u8) -> u8 {
    if b.is_ascii_lowercase() {
        b - 32
    } else {
        b
    }
}

/// C: `strcasecmp(s1, s2)` — сравнение до NUL/конца, регистр складывается
///ASCII-only. Возврат: разность сложенных байтов в первой различающейся
/// позиции (как `strcasecmp` в glibc для ASCII).
pub fn lstrcmpi_a(c1: &[u8], c2: &[u8]) -> i32 {
    let mut i = 0usize;
    loop {
        let a = c1.get(i).copied().unwrap_or(0);
        let b = c2.get(i).copied().unwrap_or(0);
        let (fa, fb) = (fold_ascii_upper(a), fold_ascii_upper(b));
        if fa != fb {
            return fa as i32 - fb as i32;
        }
        if a == 0 || b == 0 {
            return 0;
        }
        i += 1;
    }
}

/// NUL-terminated slice до первого 0 (без него).
fn up_to_nul(s: &[u8]) -> &[u8] {
    match s.iter().position(|&b| b == 0) {
        Some(p) => &s[..p],
        None => s,
    }
}

/// C: `strncpy(dest, src, num)` — копирует до `num` байт из `src`
/// (до NUL), остаток dest забивает NUL; если src длиннее num —
/// терминатор не пишется. Возвращает число записанных байт (= min(num, dest.len())).
pub fn lstrcpyn_a(dest: &mut [u8], src: &[u8], num: usize) -> usize {
    let n = num.min(dest.len());
    let s = up_to_nul(src);
    for i in 0..n {
        dest[i] = if i < s.len() { s[i] } else { 0 };
    }
    n
}

/// C: `strlen(s)` по слайсу (до первого NUL или конца).
pub fn lstrlen_a(s: &[u8]) -> i32 {
    up_to_nul(s).len() as i32
}

/// C: `lstrlenW(s)`: длина в WCHAR до NUL.
pub fn lstrlen_w(s: &[u16]) -> i32 {
    match s.iter().position(|&c| c == 0) {
        Some(p) => p as i32,
        None => s.len() as i32,
    }
}

/// C: `lstrcpynWtoA` — цикл `while moved<count { *dest=(char)*src; moved++;
/// if(*src==0) break; src++; dest++; }`: NUL копируется и цикл рвётся после
/// него. Возвращает число записанных байт (кламп по dest.len()).
pub fn lstrcpyn_w_to_a(dest: &mut [u8], src: &[u16], count: i32) -> usize {
    if count <= 0 {
        return 0;
    }
    let max = (count as usize).min(dest.len());
    let mut written = 0usize;
    for i in 0..max {
        let c = src.get(i).copied().unwrap_or(0);
        dest[i] = (c & 0xff) as u8;
        written = i + 1;
        if c == 0 {
            break;
        }
    }
    written
}

/// C: `toupper((char)x)` + проверка старшего байта в `wcsnicmp`:
/// младший байт, ASCII-fold в верхний регистр.
fn wcs_toupper_low(v: u16) -> u16 {
    let b = (v & 0xff) as u8;
    fold_ascii_upper(b) as u16
}

/// C: `wcsnicmp(s1, s2, n)` — точная логика: пока n>0, если
/// `((s1|s2) & 0xff00) != 0` или toupper-младшие-байты различаются —
/// возврат по знаковому сравнению полных u16 (при равных и нулевых — 0);
/// иначе шаг вперёд. Слайсы за концом трактуются как NUL (в C — чтение за
/// пределом, UB).
pub fn wcsnicmp(s1: &[u16], s2: &[u16], n: i32) -> i32 {
    let mut n = n;
    let mut i = 0usize;
    while n > 0 {
        let a = s1.get(i).copied().unwrap_or(0);
        let b = s2.get(i).copied().unwrap_or(0);
        if ((a | b) & 0xff00) != 0 || wcs_toupper_low(a) != wcs_toupper_low(b) {
            if a < b {
                return -1;
            } else if a > b {
                return 1;
            } else if a == 0 {
                return 0;
            }
        }
        i += 1;
        n -= 1;
    }
    0
}

// ---- строковые C-указательные обёртки ----

/// C: `lstrcmpiA(c1, c2)` = `strcasecmp`. Guard: null/null→0, null/x→-1, x/null→1.
pub unsafe fn lstrcmpiA(c1: LPCSTR, c2: LPCSTR) -> INT {
    match (c1.is_null(), c2.is_null()) {
        (true, true) => 0,
        (true, false) => -1,
        (false, true) => 1,
        (false, false) => lstrcmpi_a(CStr::from_ptr(c1).to_bytes(), CStr::from_ptr(c2).to_bytes()),
    }
}

/// C: `lstrcpynA(dest, src, num)` = `strncpy`. Guard: null dest → null;
/// null src → dest без изменений; num<=0 → dest.
pub unsafe fn lstrcpynA(dest: LPSTR, src: LPCSTR, num: INT) -> LPSTR {
    if dest.is_null() || num <= 0 {
        return dest;
    }
    if src.is_null() {
        return dest;
    }
    let mut terminated = false;
    for i in 0..num as usize {
        let b = if terminated {
            0
        } else {
            let v = *src.add(i);
            if v == 0 {
                terminated = true;
            }
            v
        };
        *dest.add(i) = b;
    }
    dest
}

/// C: `lstrlenA(s)` = `strlen`. Guard: null → 0 (в C краш).
pub unsafe fn lstrlenA(s: LPCSTR) -> INT {
    if s.is_null() {
        0
    } else {
        CStr::from_ptr(s).to_bytes().len() as INT
    }
}

/// C: `lstrlenW(s)`: null → 0, иначе подсчёт до NUL.
pub unsafe fn lstrlenW(s: LPCWSTR) -> INT {
    if s.is_null() {
        return 0;
    }
    let mut l: INT = 0;
    while *s.add(l as usize) != 0 {
        l += 1;
    }
    l
}

/// C: `lstrcpynWtoA(dest, src, count)`: null dest/src → null, иначе как в C.
pub unsafe fn lstrcpynWtoA(dest: LPSTR, src: LPCWSTR, count: INT) -> LPSTR {
    if dest.is_null() || src.is_null() {
        return std::ptr::null_mut();
    }
    let mut moved: INT = 0;
    while moved < count {
        *dest.add(moved as usize) = *src.add(moved as usize) as c_char;
        moved += 1;
        if *src.add((moved - 1) as usize) == 0 {
            break;
        }
    }
    dest
}

/// C: `wcsnicmp` по сырым указателям (нужны `n` валидных WCHAR с каждой
/// стороны или NUL внутри); guard: n<=0 или null → 0.
pub unsafe fn wcsnicmp_ptr(s1: LPCWSTR, s2: LPCWSTR, n: INT) -> i32 {
    if n <= 0 || s1.is_null() || s2.is_null() {
        return 0;
    }
    let a = std::slice::from_raw_parts(s1, n as usize);
    let b = std::slice::from_raw_parts(s2, n as usize);
    wcsnicmp(a, b, n)
}

/// C: `IsBadReadPtr(data, size)`: size==0 → 0; data==NULL → 1; иначе 0.
pub fn IsBadReadPtr(data: LPCVOID, size: UINT) -> WIN_BOOL {
    if size == 0 {
        return 0;
    }
    if data.is_null() {
        return 1;
    }
    0
}

// ---- HEAP_strdup* : safe-ядра ----

/// C: `HEAP_strdupA` тело (malloc+strcpy): копия строки с NUL.
pub fn heap_strdup_a_core(s: &[u8]) -> Vec<u8> {
    let mut v = up_to_nul(s).to_vec();
    v.push(0);
    v
}

/// C: `HEAP_strdupAtoW`: каждый `(short)string[i]` (знаковое расширение
/// `char`) для i in 0..=len, включая завершающий NUL.
pub fn heap_strdup_a_to_w_core(s: &[u8]) -> Vec<u16> {
    let s = up_to_nul(s);
    let mut v: Vec<u16> = s.iter().map(|&b| (b as i8 as i16) as u16).collect();
    v.push(0);
    v
}

/// C: `HEAP_strdupWtoA`: каждый `(char)string[i]` для i in 0..=len,
/// включая NUL (в C аллоцируется size+2, пишется size+1).
pub fn heap_strdup_w_to_a_core(s: &[u16]) -> Vec<u8> {
    match s.iter().position(|&c| c == 0) {
        Some(p) => s[..=p].iter().map(|&c| (c & 0xff) as u8).collect(),
        None => {
            let mut v: Vec<u8> = s.iter().map(|&c| (c & 0xff) as u8).collect();
            v.push(0);
            v
        }
    }
}

/// C: `HEAP_strdupA(heap, flags, string)` с явной OS: heap/flags в C
/// игнорируются, аллокация — `strlen+1`. Guard: null string → null (в C краш).
pub unsafe fn heap_strdup_a_os<O: Win32ExtOs>(os: &O, _heap: HANDLE, _flags: DWORD, string: LPCSTR) -> LPSTR {
    if string.is_null() {
        return std::ptr::null_mut();
    }
    let bytes = CStr::from_ptr(string).to_bytes();
    let ptr = os.heap_alloc((bytes.len() + 1) as DWORD, false) as *mut u8;
    if !ptr.is_null() {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
        *ptr.add(bytes.len()) = 0;
    }
    ptr as LPSTR
}

/// C: `HEAP_strdupAtoW(heap, flags, string)`: null → null; аллокация
/// `(len+1)*sizeof(WCHAR)`, элементы 0..=len.
pub unsafe fn heap_strdup_a_to_w_os<O: Win32ExtOs>(os: &O, _heap: HANDLE, _flags: DWORD, string: LPCSTR) -> LPWSTR {
    if string.is_null() {
        return std::ptr::null_mut();
    }
    let bytes = CStr::from_ptr(string).to_bytes();
    let ptr = os.heap_alloc(((bytes.len() + 1) * 2) as DWORD, false) as *mut WCHAR;
    if !ptr.is_null() {
        for i in 0..=bytes.len() {
            let v = if i < bytes.len() {
                (bytes[i] as i8 as i16) as WCHAR
            } else {
                0
            };
            *ptr.add(i) = v;
        }
    }
    ptr
}

/// C: `HEAP_strdupWtoA(heap, flags, string)`: null → null; аллокация
/// `size+2`, пишутся size+1 байт (включая NUL).
pub unsafe fn heap_strdup_w_to_a_os<O: Win32ExtOs>(os: &O, _heap: HANDLE, _flags: DWORD, string: LPCWSTR) -> LPSTR {
    if string.is_null() {
        return std::ptr::null_mut();
    }
    let mut size = 0usize;
    while *string.add(size) != 0 {
        size += 1;
    }
    let ptr = os.heap_alloc((size + 2) as DWORD, false) as *mut u8;
    if !ptr.is_null() {
        for i in 0..=size {
            *ptr.add(i) = (*string.add(i) & 0xff) as u8;
        }
    }
    ptr as LPSTR
}

/// C: `HEAP_strdupA(...)` (без явного OS: LinuxOs на unix, заглушка иначе).
pub unsafe fn HEAP_strdupA(heap: HANDLE, flags: DWORD, string: LPCSTR) -> LPSTR {
    heap_strdup_a_os(&default_ext_os(), heap, flags, string)
}
/// C: `HEAP_strdupAtoW(...)` (без явного OS: LinuxOs на unix, заглушка иначе).
pub unsafe fn HEAP_strdupAtoW(heap: HANDLE, flags: DWORD, string: LPCSTR) -> LPWSTR {
    heap_strdup_a_to_w_os(&default_ext_os(), heap, flags, string)
}
/// C: `HEAP_strdupWtoA(...)` (без явного OS: LinuxOs на unix, заглушка иначе).
pub unsafe fn HEAP_strdupWtoA(heap: HANDLE, flags: DWORD, string: LPCWSTR) -> LPSTR {
    heap_strdup_w_to_a_os(&default_ext_os(), heap, flags, string)
}

// ---- FILE_dommap / FILE_munmap ----

fn warn_large_offset() {
    print!("offsets larger than 4Gb not supported\n");
}

/// C: `FILE_dommap` с явной OS. Логика 1-в-1: предупреждение при
/// size_high/offset_high; mmap (anon при handle==-1, иначе файловый);
/// при MAP_FAILED — только для файлов и только при ENOEXEC/EINVAL —
/// анонимный reserve (PROT_READ|PROT_WRITE, те же flags), lseek в offset,
/// read целиком, lseek обратно, mprotect в запрошенный prot; при
/// PROT_WRITE нельзя подделывать MAP_SHARED (и требуются MAP_PRIVATE).
pub fn file_dommap_os<O: Win32ExtOs>(
    os: &O,
    unix_handle: i32,
    start: LPVOID,
    size_high: DWORD,
    size_low: DWORD,
    offset_high: DWORD,
    offset_low: DWORD,
    prot: i32,
    flags: i32,
) -> LPVOID {
    if size_high != 0 || offset_high != 0 {
        warn_large_offset();
    }
    let mut ret = if unix_handle == -1 {
        os.mmap_anon(start, size_low, prot, flags, offset_low)
    } else {
        os.mmap(start, size_low, prot, flags, unix_handle, offset_low)
    };
    if ret != MAP_FAILED {
        return ret;
    }
    if unix_handle == -1 {
        return ret;
    }
    let errno = os.last_errno();
    if errno != ENOEXEC && errno != EINVAL {
        return ret;
    }
    if prot & PROT_WRITE != 0 {
        if flags & MAP_SHARED != 0 {
            return ret;
        }
        if flags & MAP_PRIVATE == 0 {
            return ret;
        }
    }
    ret = file_dommap_os(
        os,
        -1,
        start,
        size_high,
        size_low,
        0,
        0,
        PROT_READ | PROT_WRITE,
        flags,
    );
    if ret == MAP_FAILED {
        return ret;
    }
    let pos = os.lseek(unix_handle, offset_low as i32, SEEK_SET);
    if pos == -1 {
        file_munmap_os(os, ret, size_high, size_low);
        return MAP_FAILED;
    }
    os.read(unix_handle as HANDLE, ret, size_low);
    os.lseek(unix_handle, pos, SEEK_SET);
    os.mprotect(ret, size_low, prot);
    ret
}

/// C: `FILE_dommap(...)` (без явного OS: LinuxOs на unix, заглушка иначе).
pub fn FILE_dommap(
    unix_handle: i32,
    start: LPVOID,
    size_high: DWORD,
    size_low: DWORD,
    offset_high: DWORD,
    offset_low: DWORD,
    prot: i32,
    flags: i32,
) -> LPVOID {
    file_dommap_os(
        &default_ext_os(),
        unix_handle,
        start,
        size_high,
        size_low,
        offset_high,
        offset_low,
        prot,
        flags,
    )
}

/// C: `FILE_munmap(start, size_high, size_low)` с явной OS:
/// предупреждение при size_high, затем `munmap(start, size_low)`.
pub fn file_munmap_os<O: Win32ExtOs>(os: &O, start: LPVOID, size_high: DWORD, size_low: DWORD) -> i32 {
    if size_high != 0 {
        warn_large_offset();
    }
    os.munmap(start, size_low)
}

/// C: `FILE_munmap(...)` (без явного OS: LinuxOs на unix, заглушка иначе).
pub fn FILE_munmap(start: LPVOID, size_high: DWORD, size_low: DWORD) -> i32 {
    file_munmap_os(&default_ext_os(), start, size_high, size_low)
}

// ---- реестры file_mapping / virt_alloc ----

/// C: `struct file_mapping_s` (без next/prev — порядок хранит [`ExtState`];
/// `name` — байты C-строки без NUL, `None` = NULL в C).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileMapping {
    /// C: `int mapping_size`.
    pub mapping_size: i32,
    /// C: `char* name` (NULL → None).
    pub name: Option<Vec<u8>>,
    /// C: `LPVOID handle` (адрес mmap, он же HANDLE).
    pub handle: LPVOID,
}

/// C: `struct virt_alloc_s` (без next/prev); `state`: 0 = только RESERVE,
/// 1 = иначе (C: `type == MEM_RESERVE ? 0 : 1`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtAlloc {
    /// C: `int mapping_size` (здесь usize — см. отклонения в шапке).
    pub mapping_size: usize,
    /// C: `char* address`.
    pub address: LPVOID,
    /// C: `int state`.
    pub state: i32,
}

/// Состояние C-глобалок `fm`/`vm`: векторы в порядке head→tail
/// (push = вставка в хвост), последний элемент — C-указатель `fm`/`vm`.
#[derive(Debug, Default, Clone)]
pub struct ExtState {
    /// C: статичный список `fm`.
    pub file_mappings: Vec<FileMapping>,
    /// C: статичный список `vm`.
    pub virt_allocs: Vec<VirtAlloc>,
}

/// C: выбор доступа в `CreateFileMappingA`: PAGE_READONLY → PROT_READ,
/// иначе PROT_READ|PROT_WRITE (PAGE_EXECUTE* в C игнорируются).
pub fn file_mapping_prot(fl_protect: DWORD) -> i32 {
    if fl_protect & PAGE_READONLY != 0 {
        PROT_READ
    } else {
        PROT_READ | PROT_WRITE
    }
}

/// Чистая подготовка адреса/размера `VirtualAlloc` (без вызова OS):
/// - `(type & (MEM_RESERVE|MEM_COMMIT)) == 0` → None;
/// - RESERVE: адрес вниз до 64K-границы, size += смещение;
/// - COMMIT: адрес вниз до страницы, size += смещение;
/// - RESERVE: size минимум 0x10000; size вверх до кратности странице.
pub fn virtual_alloc_adjust(address: usize, size: usize, typ: DWORD, page_size: usize) -> Option<(usize, usize)> {
    if typ & (MEM_RESERVE | MEM_COMMIT) == 0 {
        return None;
    }
    let mut address = address;
    let mut size = size;
    if typ & MEM_RESERVE != 0 && address & 0xffff != 0 {
        size = size.wrapping_add(address & 0xffff);
        address &= !0xffff;
    }
    if typ & MEM_COMMIT != 0 && page_size != 0 && address % page_size != 0 {
        size = size.wrapping_add(address % page_size);
        address = address.wrapping_sub(address % page_size);
    }
    if typ & MEM_RESERVE != 0 && size < 0x10000 {
        size = 0x10000;
    }
    if page_size != 0 && size % page_size != 0 {
        size = size.wrapping_add(page_size - size % page_size);
    }
    Some((address, size))
}

impl ExtState {
    /// Пустое состояние (fm == vm == NULL).
    pub fn new() -> Self {
        ExtState {
            file_mappings: Vec::new(),
            virt_allocs: Vec::new(),
        }
    }

    /// C: `CreateFileMappingA(handle, lpAttr, flProtect, dwMaxHigh, dwMaxLow,
    /// name)` с явной OS. `handle` как i32 < 0 — анонимный маппинг размером
    /// `dwMaxLow`; иначе размер — результат `lseek(END)` с возвратом в SEEK_SET.
    /// `lpAttr`/`dwMaxHigh` в C не используются. При успехе mmap запись
    /// добавляется в хвост списка, возвращается `(HANDLE)answer`; при
    /// MAP_FAILED — null. `name` — байты без NUL (None = NULL в C).
    pub fn create_file_mapping_a_os<O: Win32ExtOs>(
        &mut self,
        os: &O,
        handle: HANDLE,
        _lp_attr: LPSECURITY_ATTRIBUTES,
        fl_protect: DWORD,
        _dw_max_high: DWORD,
        dw_max_low: DWORD,
        name: Option<&[u8]>,
    ) -> HANDLE {
        let h_file = handle as usize as i32;
        let anon = h_file < 0;
        let len: DWORD = if !anon {
            let end = os.lseek(h_file, 0, SEEK_END);
            os.lseek(h_file, 0, SEEK_SET);
            end as DWORD
        } else {
            dw_max_low
        };
        let mmap_access = file_mapping_prot(fl_protect);
        let answer = if anon {
            os.mmap_anon(std::ptr::null_mut(), len, mmap_access, MAP_PRIVATE, 0)
        } else {
            os.mmap(std::ptr::null_mut(), len, mmap_access, MAP_PRIVATE, h_file, 0)
        };
        if answer != MAP_FAILED {
            self.file_mappings.push(FileMapping {
                mapping_size: len as i32,
                name: name.map(|n| n.to_vec()),
                handle: answer,
            });
            answer
        } else {
            std::ptr::null_mut()
        }
    }

    /// C: `UnmapViewOfFile(handle)` с явной OS. ВНИМАНИЕ, баг оригинала:
    /// обход начинается с `fm` (хвоста) по `next`, поэтому проверяется только
    /// последняя запись; возврат — результат `munmap` (0 = успех).
    pub fn unmap_view_of_file_os<O: Win32ExtOs>(&mut self, os: &O, handle: LPVOID) -> WIN_BOOL {
        let found = matches!(self.file_mappings.last(), Some(p) if p.handle == handle);
        if !found {
            return 0;
        }
        let p = self.file_mappings.last().unwrap();
        let result = os.munmap(handle, p.mapping_size as DWORD);
        self.file_mappings.pop();
        result
    }

    /// C: `OpenFileMappingA(access, prot, name)` поиск по имени: обход от
    /// хвоста по `prev` (т.е. от последнего к первому), `strcmp` по байтам;
    /// записи с NULL-имени пропускаются. `access`/`prot` в C не используются
    /// (они — параметры свободной обёртки). Не найдено / список пуст → null.
    pub fn open_file_mapping_a(&self, name: &[u8]) -> HANDLE {
        for p in self.file_mappings.iter().rev() {
            if let Some(n) = &p.name {
                if n.as_slice() == name {
                    return p.handle;
                }
            }
        }
        std::ptr::null_mut()
    }

    /// C: `VirtualAlloc(address, size, type, protection)` с явной OS.
    /// `protection` в C игнорируется (mmap всегда PROT_READ|WRITE|EXEC,
    /// MAP_PRIVATE). При заданном адресе — проверка перекрытий по списку
    /// (хвост→голова): непересекающиеся пропускаются; попадание целиком в
    /// зарезервированный (state==0) участок + MEM_COMMIT → вернуть адрес
    /// без изменения state; любое иное перекрытие → null. Если mmap вернул
    /// не тот адрес — munmap(answer) + errno=EINVAL + null.
    pub fn virtual_alloc_os<O: Win32ExtOs>(
        &mut self,
        os: &O,
        address: LPVOID,
        size: DWORD,
        typ: DWORD,
        _protection: DWORD,
    ) -> LPVOID {
        let page_size = os.page_size();
        let (address_usize, size_usize) = match virtual_alloc_adjust(address as usize, size as usize, typ, page_size) {
            Some(v) => v,
            None => return std::ptr::null_mut(),
        };
        if address_usize != 0 {
            for node in self.virt_allocs.iter().rev() {
                let node_addr = node.address as usize;
                let node_end = node_addr + node.mapping_size;
                if address_usize >= node_end {
                    continue;
                }
                if address_usize + size_usize <= node_addr {
                    continue;
                }
                if node.state == 0
                    && address_usize >= node_addr
                    && address_usize + size_usize <= node_end
                    && typ & MEM_COMMIT != 0
                {
                    return address_usize as LPVOID;
                }
                return std::ptr::null_mut();
            }
        }
        let mut answer = os.mmap_anon(
            address_usize as LPVOID,
            size_usize as DWORD,
            PROT_READ | PROT_WRITE | PROT_EXEC,
            MAP_PRIVATE,
            0,
        );
        if answer != MAP_FAILED && address_usize != 0 && answer as usize != address_usize {
            os.munmap(answer, size_usize as DWORD);
            answer = MAP_FAILED;
            os.set_errno(EINVAL);
        }
        if answer == MAP_FAILED {
            return std::ptr::null_mut();
        }
        self.virt_allocs.push(VirtAlloc {
            mapping_size: size_usize,
            address: answer,
            state: if typ == MEM_RESERVE { 0 } else { 1 },
        });
        answer
    }

    /// C: `VirtualFree(address, dwSize, dwFreeType)` с явной OS
    /// (`dwSize`/`dwFreeType` в C игнорируются). Поиск по списку
    /// (хвост→голова) по точному адресу: munmap всего участка, удаление
    /// записи, возврат 0; не найдено → -1. Результат munmap в C не возвращается.
    pub fn virtual_free_os<O: Win32ExtOs>(&mut self, os: &O, address: LPVOID, _dw_size: SIZE_T, _dw_free_type: DWORD) -> WIN_BOOL {
        for idx in (0..self.virt_allocs.len()).rev() {
            if address == self.virt_allocs[idx].address {
                let node = self.virt_allocs[idx].clone();
                os.munmap(node.address, node.mapping_size as DWORD);
                self.virt_allocs.remove(idx);
                return 0;
            }
        }
        -1
    }
}

// ---- глобальное состояние C-статиков fm/vm + свободные обёртки ----

thread_local! {
    static EXT_STATE: RefCell<ExtState> = RefCell::new(ExtState::new());
}

fn with_state<R>(f: impl FnOnce(&mut ExtState) -> R) -> R {
    EXT_STATE.with(|s| f(&mut *s.borrow_mut()))
}

/// C: `CreateFileMappingA(...)` на глобальном состоянии (без явного OS:
/// LinuxOs на unix, заглушка иначе). Guard: null name → None (как NULL в C).
#[allow(clippy::not_unsafe_ptr_arg_deref)] // C-контракт: указатели валидны у вызывающего
pub fn CreateFileMappingA(
    handle: HANDLE,
    lp_attr: LPSECURITY_ATTRIBUTES,
    fl_protect: DWORD,
    dw_max_high: DWORD,
    dw_max_low: DWORD,
    name: LPCSTR,
) -> HANDLE {
    let name_owned: Option<Vec<u8>> = if name.is_null() {
        None
    } else {
        Some(unsafe { CStr::from_ptr(name) }.to_bytes().to_vec())
    };
    with_state(|s| {
        s.create_file_mapping_a_os(
            &default_ext_os(),
            handle,
            lp_attr,
            fl_protect,
            dw_max_high,
            dw_max_low,
            name_owned.as_deref(),
        )
    })
}

/// C: `UnmapViewOfFile(handle)` на глобальном состоянии (без явного OS: LinuxOs на unix, заглушка иначе).
pub fn UnmapViewOfFile(handle: LPVOID) -> WIN_BOOL {
    with_state(|s| s.unmap_view_of_file_os(&default_ext_os(), handle))
}

/// C: `OpenFileMappingA(access, prot, name)` на глобальном состоянии;
/// `access`/`prot` игнорируются. Guard: null name → null (как в C).
#[allow(clippy::not_unsafe_ptr_arg_deref)] // C-контракт: указатели валидны у вызывающего
pub fn OpenFileMappingA(_access: DWORD, _prot: WIN_BOOL, name: LPCSTR) -> HANDLE {
    if name.is_null() {
        return std::ptr::null_mut();
    }
    let bytes = unsafe { CStr::from_ptr(name) }.to_bytes();
    EXT_STATE.with(|s| s.borrow().open_file_mapping_a(bytes))
}

/// C: `VirtualAlloc(...)` на глобальном состоянии (без явного OS: LinuxOs
/// на unix, заглушка иначе). page_size берётся trait-методом до adjust —
/// как и в C-порядке здесь это происходит до раннего выхода по `type==0`.
pub fn VirtualAlloc(address: LPVOID, size: DWORD, typ: DWORD, protection: DWORD) -> LPVOID {
    with_state(|s| s.virtual_alloc_os(&default_ext_os(), address, size, typ, protection))
}

/// C: `VirtualFree(...)` на глобальном состоянии (без явного OS: LinuxOs на unix, заглушка иначе).
pub fn VirtualFree(address: LPVOID, dw_size: SIZE_T, dw_free_type: DWORD) -> WIN_BOOL {
    with_state(|s| s.virtual_free_os(&default_ext_os(), address, dw_size, dw_free_type))
}

// ---- WideCharToMultiByte / MultiByteToWideChar : safe-ядра ----

/// Эффективная длина источника: srclen==-1 → до NUL включительно.
fn effective_len_srclen<T: PartialEq + Copy>(src: &[T], srclen: i32, zero: T) -> i32 {
    if srclen == -1 {
        match src.iter().position(|&x| x == zero) {
            Some(p) => (p + 1) as i32,
            None => src.len() as i32,
        }
    } else {
        srclen
    }
}

/// C: `WideCharToMultiByte(codepage, flags, src, srclen, dest, destlen,
/// defch, used_defch)` — тело: codepage/flags/defch игнорируются;
/// destlen==0 → возврат srclen (used_defch НЕ трогается); иначе
/// used_defch=0 и копирование min(srclen,destlen) элементов с усечением
/// WCHAR в младший байт. Возврат — min(srclen,destlen) (копий клампятся
/// длинами слайсов).
pub fn wide_char_to_multi_byte(
    dest: &mut [u8],
    src: &[u16],
    srclen: i32,
    destlen: i32,
    used_defch: Option<&mut WIN_BOOL>,
) -> i32 {
    let srclen = effective_len_srclen(src, srclen, 0);
    if destlen == 0 {
        return srclen;
    }
    if let Some(u) = used_defch {
        *u = 0;
    }
    let ret = srclen.min(destlen);
    if ret <= 0 {
        return ret;
    }
    let n = (ret as usize).min(dest.len()).min(src.len());
    for i in 0..n {
        dest[i] = (src[i] & 0xff) as u8;
    }
    ret
}

/// C: `MultiByteToWideChar(codepage, flags, src, srclen, dest, destlen)` —
/// тело без used_defch: destlen==0 → srclen; иначе копирование min элементов
/// с расширением `char`→WCHAR (знаковое расширение, как в C).
pub fn multi_byte_to_wide_char(dest: &mut [u16], src: &[u8], srclen: i32, destlen: i32) -> i32 {
    let srclen = effective_len_srclen(src, srclen, 0);
    if destlen == 0 {
        return srclen;
    }
    let ret = srclen.min(destlen);
    if ret <= 0 {
        return ret;
    }
    let n = (ret as usize).min(dest.len()).min(src.len());
    for i in 0..n {
        dest[i] = (src[i] as i8 as i32) as u16;
    }
    ret
}

/// C: `WideCharToMultiByte` по сырым указателям. Guard: null src → 0;
/// null dest при destlen>0 трактуется как пустой буфер (копий нет, возврат
/// как в C, used_defch всё равно выставляется при destlen!=0).
pub unsafe fn WideCharToMultiByte(
    _codepage: UINT,
    _flags: DWORD,
    src: LPCWSTR,
    srclen: INT,
    dest: LPSTR,
    destlen: INT,
    _defch: LPCSTR,
    used_defch: *mut WIN_BOOL,
) -> INT {
    if src.is_null() {
        return 0;
    }
    let src_len: usize = if srclen == -1 {
        let mut l = 0usize;
        loop {
            let v = *src.add(l);
            l += 1;
            if v == 0 {
                break;
            }
        }
        l
    } else if srclen > 0 {
        srclen as usize
    } else {
        0
    };
    let src_slice = std::slice::from_raw_parts(src, src_len);
    let mut dummy: [u8; 0] = [];
    let dest_slice: &mut [u8] = if destlen > 0 && !dest.is_null() {
        std::slice::from_raw_parts_mut(dest as *mut u8, destlen as usize)
    } else {
        &mut dummy
    };
    let used = if used_defch.is_null() {
        None
    } else {
        Some(&mut *used_defch)
    };
    wide_char_to_multi_byte(dest_slice, src_slice, srclen, destlen, used)
}

/// C: `MultiByteToWideChar` по сырым указателям. Guard аналогичен выше.
pub unsafe fn MultiByteToWideChar(
    _codepage: UINT,
    _flags: DWORD,
    src: LPCSTR,
    srclen: INT,
    dest: LPWSTR,
    destlen: INT,
) -> INT {
    if src.is_null() {
        return 0;
    }
    let src_len: usize = if srclen == -1 {
        let mut l = 0usize;
        loop {
            let v = *src.add(l);
            l += 1;
            if v == 0 {
                break;
            }
        }
        l
    } else if srclen > 0 {
        srclen as usize
    } else {
        0
    };
    let src_slice = std::slice::from_raw_parts(src as *const u8, src_len);
    let mut dummy: [u16; 0] = [];
    let dest_slice: &mut [u16] = if destlen > 0 && !dest.is_null() {
        std::slice::from_raw_parts_mut(dest, destlen as usize)
    } else {
        &mut dummy
    };
    multi_byte_to_wide_char(dest_slice, src_slice, srclen, destlen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::ffi::CString;

    struct FakeOs {
        page_size: usize,
        fd_mmap_ret: LPVOID,
        errno: Cell<i32>,
        munmap_ret: i32,
        munmap_calls: Cell<usize>,
        anon_calls: Cell<usize>,
        lseek_ret: i32,
        read_ret: i32,
        mprotect_calls: Cell<usize>,
    }

    impl FakeOs {
        fn new() -> Self {
            FakeOs {
                page_size: 4096,
                fd_mmap_ret: MAP_FAILED,
                errno: Cell::new(0),
                munmap_ret: 0,
                munmap_calls: Cell::new(0),
                anon_calls: Cell::new(0),
                lseek_ret: 0,
                read_ret: 0,
                mprotect_calls: Cell::new(0),
            }
        }
        fn anon_ptr(&self) -> LPVOID {
            (0x60000usize + self.anon_calls.get() * 0x10000) as LPVOID
        }
    }

    impl Win32ExtOs for FakeOs {
        fn heap_alloc(&self, _size: DWORD, _zero: bool) -> LPVOID {
            std::ptr::null_mut()
        }
        fn heap_free(&self, _mem: LPVOID) {}
        fn read(&self, _h: HANDLE, _m: LPVOID, _s: DWORD) -> i32 {
            self.read_ret
        }
        fn mmap_anon(&self, _st: LPVOID, _s: DWORD, _p: i32, _f: i32, _o: DWORD) -> LPVOID {
            let p = self.anon_ptr();
            self.anon_calls.set(self.anon_calls.get() + 1);
            p
        }
        fn mmap(&self, _st: LPVOID, _s: DWORD, _p: i32, _f: i32, _fd: i32, _o: DWORD) -> LPVOID {
            self.fd_mmap_ret
        }
        fn munmap(&self, _st: LPVOID, _s: DWORD) -> i32 {
            self.munmap_calls.set(self.munmap_calls.get() + 1);
            self.munmap_ret
        }
        fn mprotect(&self, _a: LPVOID, _s: DWORD, _p: i32) -> i32 {
            self.mprotect_calls.set(self.mprotect_calls.get() + 1);
            0
        }
        fn lseek(&self, _fd: i32, _off: i32, _w: i32) -> i32 {
            self.lseek_ret
        }
        fn page_size(&self) -> usize {
            self.page_size
        }
        fn last_errno(&self) -> i32 {
            self.errno.get()
        }
        fn set_errno(&self, e: i32) {
            self.errno.set(e);
        }
    }

    #[test]
    fn dbg_stubs_return_zero() {
        assert_eq!(dbg_header_err("ch", "f"), 0);
        assert_eq!(dbg_header_warn("ch", "f"), 0);
        assert_eq!(dbg_header_fixme("ch", "f"), 0);
        assert_eq!(dbg_header_trace("ch", "f"), 0);
        assert_eq!(dbg_vprintf("%d", format_args!("{}", 1)), 0);
        assert_eq!(ldr__vprintf(format_args!("")), 0);
        assert_eq!(__vprintf(format_args!("")), 0);
    }

    #[test]
    fn heap_handle_and_last_error() {
        assert_eq!(GetProcessHeap() as usize, 1);
        SetLastError(42);
        assert_eq!(GetLastError(), 42);
        SetLastError(0);
        assert_eq!(GetLastError(), 0);
    }

    #[test]
    fn string_cores() {
        assert_eq!(lstrcmpi_a(b"AbC", b"aBc"), 0);
        assert!(lstrcmpi_a(b"abc", b"abd") < 0);
        assert!(lstrcmpi_a(b"abd", b"abc") > 0);
        assert_eq!(lstrcmpi_a(b"", b""), 0);
        assert!(lstrcmpi_a(b"a", b"") > 0);

        let mut dest = [0xffu8; 6];
        // короткий src: padding NUL до num
        let n = lstrcpyn_a(&mut dest, b"ab", 5);
        assert_eq!(n, 5);
        assert_eq!(&dest, b"ab\0\0\0\xff");
        // длинный src: без терминатора
        let mut dest2 = [0u8; 3];
        assert_eq!(lstrcpyn_a(&mut dest2, b"abcdef", 3), 3);
        assert_eq!(&dest2, b"abc");

        assert_eq!(lstrlen_a(b"abc\0def"), 3);
        assert_eq!(lstrlen_a(b"abc"), 3);
        assert_eq!(lstrlen_w(&[97, 98, 0, 99]), 2);
        assert_eq!(lstrlen_w(&[]), 0);

        // lstrcpynWtoA: NUL копируется, счётчик = позиция+1
        let mut dest3 = [0xffu8; 6];
        let w = lstrcpyn_w_to_a(&mut dest3, &[120, 0, 121], 6);
        assert_eq!(w, 2);
        assert_eq!(&dest3[..2], b"x\0");
        // count меньше строки: без NUL
        let mut dest4 = [0u8; 4];
        assert_eq!(lstrcpyn_w_to_a(&mut dest4, &[65, 66, 67, 68], 2), 2);
        assert_eq!(&dest4[..2], b"AB");
    }

    #[test]
    fn wcsnicmp_cases() {
        assert_eq!(wcsnicmp(&[65, 66], &[97, 98], 2), 0);
        assert_eq!(wcsnicmp(&[65, 66], &[97, 98], 1), 0);
        assert!(wcsnicmp(&[65, 67], &[97, 66], 2) > 0);
        assert!(wcsnicmp(&[65], &[66], 1) < 0);
        // старший байт различается -> сравнение полных u16
        assert!(wcsnicmp(&[0x0141], &[0x0041], 1) > 0);
        // NUL против 'A'
        assert!(wcsnicmp(&[0], &[65], 1) < 0);
        assert_eq!(wcsnicmp(&[65, 66], &[81, 81], 0), 0);
        assert_eq!(wcsnicmp(&[65, 66], &[81, 81], -3), 0);
    }

    #[test]
    fn bad_read_ptr_and_strdup_cores() {
        assert_eq!(IsBadReadPtr(std::ptr::null(), 0), 0);
        assert_eq!(IsBadReadPtr(std::ptr::null(), 10), 1);
        assert_eq!(IsBadReadPtr(1 as LPCVOID, 10), 0);

        assert_eq!(heap_strdup_a_core(b"abc"), b"abc\0".to_vec());
        assert_eq!(strings_to_w(b"AB"), vec![65u16, 66, 0]);
        assert_eq!(heap_strdup_w_to_a_core(&[65, 66, 0, 67]), vec![65u8, 66, 0]);
        assert_eq!(heap_strdup_w_to_a_core(&[0x141, 0]), vec![0x41u8, 0]);
        // знаковое расширение char>0x7f в AtoW
        assert_eq!(heap_strdup_a_to_w_core(&[0xe9]), vec![0xffe9u16, 0]);
    }

    fn strings_to_w(s: &[u8]) -> Vec<u16> {
        heap_strdup_a_to_w_core(s)
    }

    #[test]
    fn char_conversions() {
        // Wide -> Multi, srclen=-1 включает NUL
        let mut dest = [0xffu8; 8];
        let mut used: WIN_BOOL = 7;
        let r = wide_char_to_multi_byte(&mut dest, &[65, 66, 0, 67], -1, 8, Some(&mut used));
        assert_eq!(r, 3);
        assert_eq!(&dest[..3], b"AB\0");
        assert_eq!(used, 0);

        // destlen==0: возврат srclen, used не трогается
        let mut used2: WIN_BOOL = 9;
        let mut dest2 = [0u8; 4];
        assert_eq!(wide_char_to_multi_byte(&mut dest2, &[65, 0], -1, 0, Some(&mut used2)), 2);
        assert_eq!(used2, 9);
        assert_eq!(wide_char_to_multi_byte(&mut dest2, &[65, 66], 2, 0, None), 2);

        // усечение при destlen меньше srclen; младший байт WCHAR
        let mut dest3 = [0u8; 4];
        assert_eq!(wide_char_to_multi_byte(&mut dest3, &[0x1ff, 0x200, 65], 3, 2, None), 2);
        assert_eq!(&dest3[..2], &[0xff, 0x00]);

        // Multi -> Wide
        let mut wdest = [0u16; 8];
        assert_eq!(multi_byte_to_wide_char(&mut wdest, b"AB", 2, 8), 2);
        assert_eq!(&wdest[..2], &[65u16, 66]);
        // srclen=-1 включает NUL
        assert_eq!(multi_byte_to_wide_char(&mut wdest, b"AB\0C", -1, 8), 3);
        assert_eq!(wdest[2], 0);
        // destlen==0
        assert_eq!(multi_byte_to_wide_char(&mut wdest, b"AB", 5, 0), 5);
        // знаковое расширение байта 0xe9
        let mut wdest2 = [0u16; 2];
        assert_eq!(multi_byte_to_wide_char(&mut wdest2, &[0xe9], 1, 2), 1);
        assert_eq!(wdest2[0], 0xffe9);
    }

    #[test]
    fn ptr_wrappers() {
        let a = CString::new("AbC").unwrap();
        let b = CString::new("aBc").unwrap();
        assert_eq!(unsafe { lstrcmpiA(a.as_ptr(), b.as_ptr()) }, 0);
        assert_eq!(unsafe { lstrlenA(a.as_ptr()) }, 3);
        assert_eq!(unsafe { lstrlenW(std::ptr::null()) }, 0);
        let w: [u16; 3] = [104, 105, 0];
        assert_eq!(unsafe { lstrlenW(w.as_ptr()) }, 2);
        assert_eq!(unsafe { wcsnicmp_ptr(w.as_ptr(), w.as_ptr(), 2) }, 0);

        let mut buf = [0xffu8; 5];
        let r = unsafe { lstrcpynA(buf.as_mut_ptr() as LPSTR, a.as_ptr(), 5) };
        assert_eq!(r, buf.as_mut_ptr() as LPSTR);
        assert_eq!(&buf, b"AbC\0\0");

        let mut wbuf = [0u8; 4];
        let r2 = unsafe { lstrcpynWtoA(wbuf.as_mut_ptr() as LPSTR, w.as_ptr(), 4) };
        assert_eq!(r2, wbuf.as_mut_ptr() as LPSTR);
        assert_eq!(&wbuf[..3], b"hi\0");

        // WideCharToMultiByte по указателям, srclen=-1
        let mut mbuf = [0u8; 6];
        let mut used: WIN_BOOL = 1;
        let rr = unsafe {
            WideCharToMultiByte(0, 0, w.as_ptr(), -1, mbuf.as_mut_ptr() as LPSTR, 6, std::ptr::null(), &mut used as *mut _)
        };
        assert_eq!(rr, 3);
        assert_eq!(&mbuf[..3], b"hi\0");
        assert_eq!(used, 0);
    }

    #[test]
    fn virtual_adjust_cases() {
        assert_eq!(virtual_alloc_adjust(0x1000, 0x1000, 0, 4096), None);
        // RESERVE: выравнивание вниз до 64K + минимум 0x10000 + округление страницы
        assert_eq!(
            virtual_alloc_adjust(0x1_2345, 0x1000, MEM_RESERVE, 4096),
            Some((0x1_0000, 0x10000))
        );
        // COMMIT (только): выравнивание вниз до страницы
        assert_eq!(
            virtual_alloc_adjust(0x1_2345, 0x1000, MEM_COMMIT, 4096),
            Some((0x1_2000, 0x2000))
        );
        // округление размера вверх до страницы
        assert_eq!(
            virtual_alloc_adjust(0, 0x1001, MEM_COMMIT, 4096),
            Some((0, 0x2000))
        );
        // RESERVE|COMMIT: сначала RESERVE (вниз до 64K, size += 0x3456),
        // затем COMMIT уже выровнен по странице; size доведён до минимума 0x10000.
        assert_eq!(
            virtual_alloc_adjust(0x2_3456, 0x1000, MEM_RESERVE | MEM_COMMIT, 4096),
            Some((0x2_0000, 0x10000))
        );
    }

    #[test]
    fn file_mapping_prot_cases() {
        assert_eq!(file_mapping_prot(PAGE_READONLY), PROT_READ);
        assert_eq!(file_mapping_prot(PAGE_READWRITE), PROT_READ | PROT_WRITE);
        assert_eq!(file_mapping_prot(PAGE_EXECUTE_READ), PROT_READ | PROT_WRITE);
    }

    #[test]
    fn file_mapping_registry_flow() {
        let os = FakeOs::new();
        let mut st = ExtState::new();
        let bad_handle = (-1isize) as HANDLE;
        let h1 = st.create_file_mapping_a_os(&os, bad_handle, std::ptr::null_mut(), PAGE_READWRITE, 0, 0x2000, Some(b"one"));
        let h2 = st.create_file_mapping_a_os(&os, bad_handle, std::ptr::null_mut(), PAGE_READONLY, 0, 0x3000, Some(b"two"));
        assert!(!h1.is_null() && !h2.is_null() && h1 != h2);
        assert_eq!(st.file_mappings.len(), 2);
        assert_eq!(st.file_mappings[0].mapping_size, 0x2000);

        // Open: обратный обход, совпадение по имени
        assert_eq!(st.open_file_mapping_a(b"one"), h1);
        assert_eq!(st.open_file_mapping_a(b"two"), h2);
        assert!(st.open_file_mapping_a(b"nope").is_null());

        // Unmap h1 (НЕ хвост): C-баг — не находится, munmap не вызван
        assert_eq!(st.unmap_view_of_file_os(&os, h1), 0);
        assert_eq!(st.file_mappings.len(), 2);
        assert_eq!(os.munmap_calls.get(), 0);

        // Unmap h2 (хвост): munmap вызван, возврат 0 (успех в C-семантике)
        assert_eq!(st.unmap_view_of_file_os(&os, h2), 0);
        assert_eq!(os.munmap_calls.get(), 1);
        assert_eq!(st.file_mappings.len(), 1);
        assert!(st.open_file_mapping_a(b"two").is_null());
        assert_eq!(st.open_file_mapping_a(b"one"), h1);
    }

    #[test]
    fn virtual_alloc_free_flow() {
        let os = FakeOs::new();
        let mut st = ExtState::new();

        // адрес 0, COMMIT: mmap даёт 0x60000, state=1
        let p = st.virtual_alloc_os(&os, std::ptr::null_mut(), 0x1000, MEM_COMMIT, 0);
        assert_eq!(p as usize, 0x60000);
        assert_eq!(st.virt_allocs.len(), 1);
        assert_eq!(st.virt_allocs[0].state, 1);
        assert_eq!(st.virt_allocs[0].mapping_size, 0x1000);

        // RESERVE-only вручную добавленный узел: COMMIT внутрь него возвращает адрес
        st.virt_allocs.push(VirtAlloc {
            mapping_size: 0x10000,
            address: 0x100000usize as LPVOID,
            state: 0,
        });
        let anon_before = os.anon_calls.get();
        let r = st.virtual_alloc_os(&os, 0x101000usize as LPVOID, 0x1000, MEM_COMMIT, 0);
        assert_eq!(r as usize, 0x101000);
        assert_eq!(os.anon_calls.get(), anon_before);
        assert_eq!(st.virt_allocs[1].state, 0); // state не поменялся (как в C)

        // перекрытие закоммиченного участка -> NULL
        let r2 = st.virtual_alloc_os(&os, 0x60000usize as LPVOID, 0x1000, MEM_COMMIT, 0);
        assert!(r2.is_null());

        // VirtualFree: найден (не хвост) -> 0 и удаление; повтор -> -1
        assert_eq!(st.virtual_free_os(&os, 0x60000usize as LPVOID, 0, 0), 0);
        assert_eq!(st.virt_allocs.len(), 1);
        assert_eq!(st.virtual_free_os(&os, 0xdead000usize as LPVOID, 0, 0), -1);

        // type==0 -> NULL до mmap
        let anon_before2 = os.anon_calls.get();
        assert!(st.virtual_alloc_os(&os, std::ptr::null_mut(), 0x1000, 0, 0).is_null());
        assert_eq!(os.anon_calls.get(), anon_before2);
    }

    #[test]
    fn file_dommap_fallback_flow() {
        // файловый mmap падает MAP_FAILED + EINVAL, prot=READ: fallback через anon+read+mprotect
        let mut os = FakeOs::new();
        os.errno = Cell::new(EINVAL);
        let r = file_dommap_os(&os, 5, std::ptr::null_mut(), 0, 0x1000, 0, 0, PROT_READ, MAP_PRIVATE);
        assert_eq!(r as usize, 0x60000);
        assert_eq!(os.anon_calls.get(), 1);
        assert_eq!(os.mprotect_calls.get(), 1);

        // PROT_WRITE + MAP_SHARED: подделка запрещена -> MAP_FAILED, anon не вызван
        let mut os2 = FakeOs::new();
        os2.errno = Cell::new(ENOEXEC);
        let r2 = file_dommap_os(&os2, 5, std::ptr::null_mut(), 0, 0x1000, 0, 0, PROT_WRITE, MAP_SHARED);
        assert_eq!(r2, MAP_FAILED);
        assert_eq!(os2.anon_calls.get(), 0);

        // другой errno: без fallback
        let mut os3 = FakeOs::new();
        os3.errno = Cell::new(13); // EACCES
        let r3 = file_dommap_os(&os3, 5, std::ptr::null_mut(), 0, 0x1000, 0, 0, PROT_READ, MAP_PRIVATE);
        assert_eq!(r3, MAP_FAILED);
        assert_eq!(os3.anon_calls.get(), 0);

        // anon handle==-1 и MAP_FAILED -> сразу возврат
        let mut os4 = FakeOs::new();
        os4.fd_mmap_ret = MAP_FAILED;
        // mmap_anon у FakeOs всегда успешен; проверяем ветку успешного fd-mmap:
        os4.fd_mmap_ret = 0x777000usize as LPVOID;
        let r4 = file_dommap_os(&os4, 5, std::ptr::null_mut(), 0, 0x1000, 0, 0, PROT_READ, MAP_PRIVATE);
        assert_eq!(r4 as usize, 0x777000);
        assert_eq!(os4.anon_calls.get(), 0);
    }

    #[test]
    fn unimplemented_stub_returns_errors_without_panic() {
        let os = UnimplementedOs;
        assert!(os.heap_alloc(8, false).is_null());
        os.heap_free(std::ptr::null_mut()); // не паника
        assert_eq!(os.read(1usize as HANDLE, std::ptr::null_mut(), 0), -1);
        assert_eq!(os.mmap_anon(std::ptr::null_mut(), 4096, PROT_READ, MAP_PRIVATE, 0), MAP_FAILED);
        assert_eq!(os.mmap(std::ptr::null_mut(), 4096, PROT_READ, MAP_PRIVATE, 0, 0), MAP_FAILED);
        assert_eq!(os.munmap(1usize as LPVOID, 4096), -1);
        assert_eq!(os.mprotect(1usize as LPVOID, 4096, PROT_READ), -1);
        assert_eq!(os.lseek(0, 0, SEEK_SET), -1);
        assert_eq!(os.page_size(), 4096);
        assert_eq!(os.last_errno(), 0);
        os.set_errno(EINVAL);
        assert_eq!(os.last_errno(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn linux_heap_alloc_free_and_zero() {
        let os = LinuxOs::new();
        let p = os.heap_alloc(32, false);
        assert!(!p.is_null());
        unsafe {
            std::ptr::write_bytes(p as *mut u8, 0xAB, 32);
            assert_eq!(*(p as *const u8), 0xAB);
            assert_eq!(*(p as *const u8).add(31), 0xAB);
        }
        // inherent-хелпер realloc: содержимое сохраняется, блок валиден
        let p2 = os.heap_realloc(p, 64);
        assert!(!p2.is_null());
        unsafe {
            assert_eq!(*(p2 as *const u8), 0xAB);
            assert_eq!(*(p2 as *const u8).add(31), 0xAB);
        }
        os.heap_free(p2);

        // HEAP_ZERO_MEMORY -> calloc: память нулевая
        let z = heap_alloc_os(&os, GetProcessHeap(), HEAP_ZERO_MEMORY, 32);
        assert!(!z.is_null());
        unsafe {
            assert!(std::slice::from_raw_parts(z as *const u8, 32).iter().all(|&b| b == 0));
        }
        assert_eq!(heap_free_os(&os, GetProcessHeap(), 0, z), 1);
        os.heap_free(std::ptr::null_mut()); // free(NULL) — no-op, не паника
    }

    #[cfg(unix)]
    #[test]
    fn linux_mmap_anon_mprotect_munmap() {
        let os = LinuxOs;
        let ps = os.page_size();
        assert!(ps >= 4096 && ps.is_power_of_two(), "page_size={ps}");
        let p = os.mmap_anon(std::ptr::null_mut(), ps as DWORD, PROT_READ | PROT_WRITE, MAP_PRIVATE, 0);
        assert!(!p.is_null() && p != MAP_FAILED);
        unsafe {
            *(p as *mut u8) = 42;
            *(p as *mut u8).add(ps - 1) = 7;
            assert_eq!(*(p as *const u8), 42);
            assert_eq!(*(p as *const u8).add(ps - 1), 7);
        }
        assert_eq!(os.mprotect(p, ps as DWORD, PROT_READ | PROT_WRITE), 0);
        assert_eq!(os.munmap(p, ps as DWORD), 0);
        // невалидные диапазоны: ядро даёт EINVAL -> -1 (len=0 и невыровненный адрес)
        assert_eq!(os.munmap(p, 0), -1);
        assert_eq!(os.munmap((p as usize + 1) as LPVOID, ps as DWORD), -1);
    }

    #[cfg(unix)]
    #[test]
    fn linux_errno_roundtrip() {
        let os = LinuxOs::new();
        os.set_errno(EINVAL);
        assert_eq!(os.last_errno(), EINVAL);
        // read по плохому fd: -1 и errno=EBADF(9) от ядра через __errno_location
        assert_eq!(os.read((-1isize) as HANDLE, std::ptr::null_mut(), 1), -1);
        assert_eq!(os.last_errno(), 9);
        os.set_errno(0);
        assert_eq!(os.last_errno(), 0);
    }

    #[cfg(unix)]
    fn temp_file(tag: &str, contents: &[u8]) -> (std::path::PathBuf, std::fs::File) {
        use std::os::unix::io::AsRawFd;
        let path = std::env::temp_dir().join(format!("w3_b086_{}_{}.bin", std::process::id(), tag));
        std::fs::write(&path, contents).unwrap();
        let file = std::fs::OpenOptions::new().read(true).open(&path).unwrap();
        let _ = file.as_raw_fd();
        (path, file)
    }

    #[cfg(unix)]
    #[test]
    fn linux_lseek_read_mmap_file() {
        use std::os::unix::io::AsRawFd;
        let os = LinuxOs;
        let (path, file) = temp_file("lseek", b"hello-linux-os!");
        let fd = file.as_raw_fd();
        assert_eq!(os.lseek(fd, 0, SEEK_END), 15);
        assert_eq!(os.lseek(fd, 0, SEEK_SET), 0);
        assert_eq!(os.lseek(fd, 6, SEEK_SET), 6);
        assert_eq!(os.lseek(fd, 0, SEEK_SET), 0);

        let mut buf = [0u8; 15];
        assert_eq!(os.read(fd as HANDLE, buf.as_mut_ptr() as LPVOID, 15), 15);
        assert_eq!(&buf, b"hello-linux-os!");

        // inherent-хелпер pread: читает с offset 6, позиция fd не двигается
        let mut buf2 = [0u8; 9];
        assert_eq!(os.pread(fd, buf2.as_mut_ptr() as LPVOID, 9, 6), 9);
        assert_eq!(&buf2, b"linux-os!");

        // файловый mmap: читаем те же байты из mapping'а
        let p = os.mmap(std::ptr::null_mut(), 4096, PROT_READ, MAP_PRIVATE, fd, 0);
        assert!(!p.is_null() && p != MAP_FAILED);
        unsafe {
            assert_eq!(std::slice::from_raw_parts(p as *const u8, 15), b"hello-linux-os!");
        }
        assert_eq!(os.munmap(p, 4096), 0);
        drop(file);
        let _ = std::fs::remove_file(&path);
    }

    #[cfg(unix)]
    #[test]
    fn linux_free_wrappers_real() {
        // HeapAlloc/HeapFree без явного OS на unix ходят в LinuxOs (malloc/calloc/free)
        let p = HeapAlloc(GetProcessHeap(), HEAP_ZERO_MEMORY, 16);
        assert!(!p.is_null());
        unsafe {
            assert!(std::slice::from_raw_parts(p as *const u8, 16).iter().all(|&b| b == 0));
        }
        assert_eq!(HeapFree(GetProcessHeap(), 0, p), 1);

        let s = CString::new("abc123").unwrap();
        let dup = unsafe { HEAP_strdupA(GetProcessHeap(), 0, s.as_ptr()) };
        assert!(!dup.is_null());
        assert_eq!(unsafe { CStr::from_ptr(dup) }, s.as_c_str());
        assert_eq!(HeapFree(GetProcessHeap(), 0, dup as LPVOID), 1);

        // VirtualAlloc/VirtualFree на глобальном состоянии против настоящего mmap
        let va = VirtualAlloc(std::ptr::null_mut(), 4096, MEM_COMMIT, PAGE_READWRITE);
        assert!(!va.is_null() && va != MAP_FAILED);
        unsafe {
            *(va as *mut u32) = 0x1234_5678;
            assert_eq!(*(va as *const u32), 0x1234_5678);
        }
        assert_eq!(VirtualFree(va, 0, 0), 0);
        assert_eq!(VirtualFree(va, 0, 0), -1); // уже удалено из реестра
    }

    #[cfg(unix)]
    #[test]
    fn linux_readfile_and_file_mapping_real() {
        use std::os::unix::io::AsRawFd;
        let os = LinuxOs;
        let (path, file) = temp_file("map", b"hello-linux-os!");
        let fd = file.as_raw_fd();

        // ReadFile обёртка (на unix — настоящий read)
        let mut buf = [0u8; 15];
        let mut result: DWORD = 0;
        let ok = ReadFile(fd as HANDLE, buf.as_mut_ptr() as LPVOID, 15, &mut result, std::ptr::null_mut());
        assert_eq!(ok, 15);
        assert_eq!(result, 15);
        assert_eq!(&buf, b"hello-linux-os!");

        // CreateFileMappingA-логика на ExtState с настоящим mmap файла
        assert_eq!(os.lseek(fd, 0, SEEK_SET), 0);
        let mut st = ExtState::new();
        let h = st.create_file_mapping_a_os(&os, fd as HANDLE, std::ptr::null_mut(), PAGE_READONLY, 0, 0, Some(b"realfile"));
        assert!(!h.is_null() && h != MAP_FAILED);
        unsafe {
            assert_eq!(std::slice::from_raw_parts(h as *const u8, 15), b"hello-linux-os!");
        }
        assert_eq!(st.open_file_mapping_a(b"realfile"), h);
        // единственный элемент — он же хвост: UnmapViewOfFile находит и munmap'ит
        assert_eq!(st.unmap_view_of_file_os(&os, h), 0);
        assert!(st.file_mappings.is_empty());
        drop(file);
        let _ = std::fs::remove_file(&path);
    }
}
