//! Порт `xash3d/loader/wine/heap.h` (56 строк) — объявления Win32-кучи
//! Wine/MPlayer loader'а: глобальные хэндлы куч, `HEAP_*`-функции,
//! SEGPTR-хелперы (макросы + inline `SEGPTR_Get`) и приватная структура
//! системной кучи `SYSTEM_HEAP_DESCR`.
//!
//! Граница порта: заголовок содержит только объявления и макросы;
//! определения (`HEAP_*`, `HeapAlloc`/`HeapFree` из `winbase.h`,
//! глобалы `SystemHeap`/`SegptrHeap`/`SystemHeapDescr`) живут в C-объектах
//! лоадера и здесь объявлены как extern-символы (линковка — на стороне
//! интегратора, как в соседних батчах). Макросы `SEGPTR_*` и inline-функция
//! [`SEGPTR_Get`] воспроизведены один в один поверх этих extern-объявлений.
//!
//! Минимальные типы из `wine/windef.h`/`winbase.h` объявлены локально и
//! помечены `dedup` — при слиянии с общим skeleton-крейтом заменить
//! каноническими (см. NEEDS в SUMMARY.md).

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

use std::ffi::{c_char, c_void};

// --- dedup: минимальные типы из wine/windef.h ---------------------------------

/// integrator: dedup with windef.h — C `typedef char CHAR`.
pub type CHAR = c_char;
/// integrator: dedup with windef.h — C `typedef unsigned short WCHAR`.
pub type WCHAR = u16;
/// integrator: dedup with windef.h — C `typedef unsigned short WORD`.
pub type WORD = u16;
/// integrator: dedup with windef.h — C `typedef unsigned int UINT`.
pub type UINT = u32;
/// integrator: dedup with windef.h — C `typedef int WIN_BOOL`.
pub type WIN_BOOL = i32;
/// integrator: dedup with windef.h — C `typedef unsigned long DWORD`
/// (значение 32-битной Wine-модели, как в соседних батчах).
pub type DWORD = u32;
/// integrator: dedup with windef.h — C `HANDLE`: при `STRICT` это `void*`,
/// без него — `UINT`; здесь взята STRICT-форма (указатель), как в W3-B086.
/// Интегратору при слиянии выбрать канонический вариант мейн-крейта.
pub type HANDLE = *mut c_void;
/// integrator: dedup with windef.h — C `typedef void *LPVOID`.
pub type LPVOID = *mut c_void;
/// integrator: dedup with windef.h — C `typedef const void *LPCVOID`.
pub type LPCVOID = *const c_void;
/// integrator: dedup with windef.h — C `typedef CHAR *LPSTR`.
pub type LPSTR = *mut CHAR;
/// integrator: dedup with windef.h — C `typedef const CHAR *LPCSTR`.
pub type LPCSTR = *const CHAR;
/// integrator: dedup with windef.h — C `typedef WCHAR *LPWSTR`.
pub type LPWSTR = *mut WCHAR;
/// integrator: dedup with windef.h — C `typedef const WCHAR *LPCWSTR`.
pub type LPCWSTR = *const WCHAR;
/// integrator: dedup with windef.h — C `typedef DWORD SEGPTR`
/// (сегментированный указатель — просто DWORD в пользовательском коде).
pub type SEGPTR = DWORD;

// --- dedup: HIWORD из wine/windef.h -------------------------------------------

/// C: `#define HIWORD(l) ((WORD)((DWORD)(l) >> 16))` (windef.h, dedup).
pub const fn hiword(l: DWORD) -> WORD {
    (l >> 16) as WORD
}

/// `HIWORD(ptr)` для указателя: C кастит указатель к `DWORD` (32 бита),
/// старшее слово этого значения решает ветку SEGPTR-хелперов.
pub fn hiword_ptr(ptr: *const c_void) -> WORD {
    hiword(ptr as usize as DWORD)
}

// --- extern-глобалы и функции лоадера (heap.h + winbase.h для макросов) -------

unsafe extern "C" {
    /// C: `extern HANDLE SystemHeap;` (heap.h).
    pub static mut SystemHeap: HANDLE;
    /// C: `extern HANDLE SegptrHeap;` (heap.h).
    pub static mut SegptrHeap: HANDLE;
    /// C: `extern SYSTEM_HEAP_DESCR *SystemHeapDescr;` (heap.h).
    pub static mut SystemHeapDescr: *mut SYSTEM_HEAP_DESCR;

    /// C: `int HEAP_IsInsideHeap(HANDLE heap, DWORD flags, LPCVOID ptr);`
    pub fn HEAP_IsInsideHeap(heap: HANDLE, flags: DWORD, ptr: LPCVOID) -> i32;
    /// C: `SEGPTR HEAP_GetSegptr(HANDLE heap, DWORD flags, LPCVOID ptr);`
    pub fn HEAP_GetSegptr(heap: HANDLE, flags: DWORD, ptr: LPCVOID) -> SEGPTR;
    /// C: `LPSTR HEAP_strdupA(HANDLE heap, DWORD flags, LPCSTR str);`
    pub fn HEAP_strdupA(heap: HANDLE, flags: DWORD, str_: LPCSTR) -> LPSTR;
    /// C: `LPWSTR HEAP_strdupW(HANDLE heap, DWORD flags, LPCWSTR str);`
    pub fn HEAP_strdupW(heap: HANDLE, flags: DWORD, str_: LPCWSTR) -> LPWSTR;
    /// C: `LPWSTR HEAP_strdupAtoW(HANDLE heap, DWORD flags, LPCSTR str);`
    pub fn HEAP_strdupAtoW(heap: HANDLE, flags: DWORD, str_: LPCSTR) -> LPWSTR;
    /// C: `LPSTR HEAP_strdupWtoA(HANDLE heap, DWORD flags, LPCWSTR str);`
    pub fn HEAP_strdupWtoA(heap: HANDLE, flags: DWORD, str_: LPCWSTR) -> LPSTR;

    /// integrator: dedup with winbase.h — C `LPVOID WINAPI HeapAlloc(HANDLE, DWORD, DWORD);`
    /// (`WINAPI`/stdcall здесь не моделируется, как в соседних батчах.)
    pub fn HeapAlloc(heap: HANDLE, flags: DWORD, dw_bytes: DWORD) -> LPVOID;
    /// integrator: dedup with winbase.h — C `WIN_BOOL WINAPI HeapFree(HANDLE, DWORD, LPVOID);`
    pub fn HeapFree(heap: HANDLE, flags: DWORD, mem: LPVOID) -> WIN_BOOL;
}

// --- SYSTEM_HEAP_DESCR (heap.h:44-52) ------------------------------------------

/// C: `typedef struct { void *gdi, *user, *cursor, *queue, *win, *root; }
/// SYSTEM_HEAP_DESCR;` — приватные данные системной кучи.
///
/// Комментарий оригинала: «you must lock the system heap before using
/// this structure». Порядок и типы полей сохранены точно; все поля —
/// непрозрачные `void*` подсистем (GDI, USER handle table, cursor info,
/// message queue, windows, X11 root window).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SYSTEM_HEAP_DESCR {
    /// `gdi` — GDI heap.
    pub gdi: *mut c_void,
    /// `user` — USER handle table.
    pub user: *mut c_void,
    /// `cursor` — cursor information.
    pub cursor: *mut c_void,
    /// `queue` — message queues descriptor.
    pub queue: *mut c_void,
    /// `win` — windows descriptor.
    pub win: *mut c_void,
    /// `root` — X11 root window.
    pub root: *mut c_void,
}

// --- SEGPTR-хелперы: inline-функция и макросы heap.h ---------------------------

/// C: `static inline SEGPTR SEGPTR_Get(LPCVOID ptr)` —
/// `HIWORD(ptr) ? HEAP_GetSegptr(SegptrHeap, 0, ptr) : (SEGPTR)ptr`.
///
/// # Safety
/// Как в C: указатель вне ветки `HIWORD==0` должен принадлежать куче
/// `SegptrHeap` (иначе UB в оригинальном `HEAP_GetSegptr`).
#[inline]
pub unsafe fn SEGPTR_Get(ptr: LPCVOID) -> SEGPTR {
    if hiword_ptr(ptr) != 0 {
        // SAFETY: вызывающий гарантирует принадлежность указателя куче
        // (контракт C-оригинала); SegptrHeap читается как глобал лоадера.
        unsafe { HEAP_GetSegptr(SegptrHeap, 0, ptr) }
    } else {
        ptr as usize as DWORD
    }
}

/// C: `#define SEGPTR_ALLOC(size) (HeapAlloc(SegptrHeap, 0, (size)))`.
#[macro_export]
macro_rules! SEGPTR_ALLOC {
    ($size:expr) => {
        // SAFETY: прямой аналог C-макроса; валидность размера — контракт
        // вызывающего (HeapAlloc сам возвращает NULL при отказе).
        unsafe { $crate::HeapAlloc($crate::SegptrHeap, 0, ($size) as $crate::DWORD) }
    };
}

/// C: `#define SEGPTR_NEW(type) ((type *)HeapAlloc(SegptrHeap, 0, sizeof(type)))`.
#[macro_export]
macro_rules! SEGPTR_NEW {
    ($ty:ty) => {
        unsafe {
            $crate::HeapAlloc(
                $crate::SegptrHeap,
                0,
                ::core::mem::size_of::<$ty>() as $crate::DWORD,
            ) as *mut $ty
        }
    };
}

/// C: `#define SEGPTR_STRDUP(str)`
/// `(HIWORD(str) ? HEAP_strdupA(SegptrHeap, 0, (str)) : (LPSTR)(str))`.
///
/// В C-макросе `str` вычисляется дважды; здесь — один раз в локальную
/// переменную (поведение для чистых выражений то же).
#[macro_export]
macro_rules! SEGPTR_STRDUP {
    ($str_:expr) => {{
        let __p: $crate::LPCSTR = $str_;
        if $crate::hiword_ptr(__p as *const ::core::ffi::c_void) != 0 {
            // SAFETY: ветка HIWORD!=0 — указатель в куче SegptrHeap (контракт C).
            unsafe { $crate::HEAP_strdupA($crate::SegptrHeap, 0, __p) }
        } else {
            __p as $crate::LPSTR
        }
    }};
}

/// C: `#define SEGPTR_STRDUP_WtoA(str)`
/// `(HIWORD(str) ? HEAP_strdupWtoA(SegptrHeap, 0, (str)) : (LPSTR)(str))`.
///
/// Каст ветки `else` в `(LPSTR)` для широкого указателя сохранён как в C.
#[macro_export]
macro_rules! SEGPTR_STRDUP_WtoA {
    ($str_:expr) => {{
        let __p: $crate::LPCWSTR = $str_;
        if $crate::hiword_ptr(__p as *const ::core::ffi::c_void) != 0 {
            // SAFETY: ветка HIWORD!=0 — указатель в куче SegptrHeap (контракт C).
            unsafe { $crate::HEAP_strdupWtoA($crate::SegptrHeap, 0, __p) }
        } else {
            __p as $crate::LPSTR
        }
    }};
}

/// C: `#define SEGPTR_GET(ptr) SEGPTR_Get(ptr)`.
#[macro_export]
macro_rules! SEGPTR_GET {
    ($ptr:expr) => {
        // SAFETY: контракт — см. `$crate::SEGPTR_Get`.
        unsafe { $crate::SEGPTR_Get($ptr) }
    };
}

/// C: `#define SEGPTR_FREE(ptr) (HIWORD(ptr) ? HeapFree(SegptrHeap, 0, (ptr)) : 0)`
/// — результат `WIN_BOOL`: 0 в ветке «уже не в куче», иначе результат `HeapFree`.
#[macro_export]
macro_rules! SEGPTR_FREE {
    ($ptr:expr) => {{
        let __p: $crate::LPCVOID = $ptr;
        if $crate::hiword_ptr(__p) != 0 {
            // SAFETY: ветка HIWORD!=0 — указатель в куче SegptrHeap (контракт C).
            unsafe { $crate::HeapFree($crate::SegptrHeap, 0, __p as $crate::LPVOID) }
        } else {
            0 as $crate::WIN_BOOL
        }
    }};
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn system_heap_descr_layout() {
        // 6 полей void* подряд в исходном порядке, без дыр.
        let p = size_of::<*mut c_void>();
        assert_eq!(size_of::<SYSTEM_HEAP_DESCR>(), 6 * p);
        assert_eq!(offset_of!(SYSTEM_HEAP_DESCR, gdi), 0);
        assert_eq!(offset_of!(SYSTEM_HEAP_DESCR, user), p);
        assert_eq!(offset_of!(SYSTEM_HEAP_DESCR, cursor), 2 * p);
        assert_eq!(offset_of!(SYSTEM_HEAP_DESCR, queue), 3 * p);
        assert_eq!(offset_of!(SYSTEM_HEAP_DESCR, win), 4 * p);
        assert_eq!(offset_of!(SYSTEM_HEAP_DESCR, root), 5 * p);
    }

    #[test]
    fn system_heap_descr_default_is_all_null() {
        let d = SYSTEM_HEAP_DESCR::default();
        assert!(d.gdi.is_null() && d.user.is_null() && d.cursor.is_null());
        assert!(d.queue.is_null() && d.win.is_null() && d.root.is_null());
        let mut e = d;
        e.root = 0x1234usize as *mut c_void;
        assert_eq!(e.root as usize, 0x1234);
        assert!(d.root.is_null()); // Copy: оригинал не изменился
    }

    #[test]
    fn hiword_matches_c_macro() {
        assert_eq!(hiword(0x0000_0000), 0);
        assert_eq!(hiword(0x0000_FFFF), 0);
        assert_eq!(hiword(0x0001_0000), 1);
        assert_eq!(hiword(0xABCD_EF01), 0xABCD);
        assert_eq!(hiword(0xFFFF_FFFF), 0xFFFF);
    }

    #[test]
    fn hiword_ptr_truncates_to_dword_like_c() {
        assert_eq!(hiword_ptr(std::ptr::null()), 0);
        assert_eq!(hiword_ptr(0x42usize as *const c_void), 0);
        assert_eq!(hiword_ptr(0x0002_0000usize as *const c_void), 2);
        // Адрес выше 32 бит: в C каст к DWORD усекает — старшее слово от
        // младших 32 бит.
        assert_eq!(hiword_ptr(0x1_0003_0000usize as *const c_void), 3);
    }

    #[test]
    fn segptr_is_dword() {
        let _: SEGPTR = 0xDEAD_BEEF;
        assert_eq!(size_of::<SEGPTR>(), size_of::<DWORD>());
    }
}
