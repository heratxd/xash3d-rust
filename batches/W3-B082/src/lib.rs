//! W3-B082 — порт `xash3d/loader/com.h` (81 строка, MPlayer COM-эмуляция).
//!
//! Заголовок без тел функций и без inline: только типы, `extern const GUID`
//! и объявления функций. Определения живут в `loader/win32.c`
//! (`CoTaskMemAlloc`/`CoTaskMemFree` — 3481/3485,
//! `RegisterComClass`/`UnregisterComClass` — 3498/3508,
//! `IID_*` — 3545/3550, `CoCreateInstance` — 3570) и здесь не воспроизводятся:
//! функции объявлены блоком `extern "C"` с точными C-сигнатурами.
//!
//! Инварианты оригинала:
//! - `#define IID_IUnknown MP_IID_IUnknown` (и аналогично `IClassFactory`) —
//!   копии, чтобы избежать коллизий символов; реальное C-имя символа —
//!   `MP_IID_*`. В Rust значения вынесены в `const` (байт-в-байт как
//!   определения в `win32.c`), алиасы `MP_IID_*` сохранены.
//! - Vtable-указатели в C могут быть `NULL` (`RegisterComClass` проверяет
//!   `!gcs`) — fn-указатели портированы как
//!   `Option<unsafe extern "C" fn(...)>`.
//! - `long`/`unsigned long`/`int` — `c_long`/`c_ulong`/`c_int` хоста
//!   (LP64 Linux, как компилируется сам loader; на границе тонка к
//!   32-битной MS DLL Win32-`LONG` — i32, см. NEEDS в SUMMARY.md).
//! - `STDCALL` (`__attribute__((__stdcall__))`) на x86_64-Linux — no-op,
//!   обе ветки `#ifdef WIN32_LOADER` своеводятся в один `extern "C"`.
//!
//! SAFETY: разыменование `IUnknown.vt` и вызовы vtable-функций допустимы
//! только для валидных объектов, как в C; владение — на стороне вызывающего.

#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals)]

use std::os::raw::{c_int, c_long, c_ulong, c_void};

// =====================================================================
// GUID — integrator: dedup
// =====================================================================

/// C: `typedef struct { uint32_t f1; uint16_t f2; f3; uint8_t f4[8]; } GUID;`
/// (блок `#ifndef GUID_TYPE` в com.h).
///
/// integrator: dedup — тот же `GUID` определён в wine-заголовках loader-а
/// (`wine/mmreg.h:64-72`, гвардией `GUID_TYPE`, а также через
/// `winnt.h`/`objbase.h`, подключаемые в `win32.c` до `com.h`); при
/// интеграции оставить один тип, layout у всех одинаковый: 16 байт,
/// `f4` по смещению 8.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct GUID {
    pub f1: u32,
    pub f2: u16,
    pub f3: u16,
    pub f4: [u8; 8],
}

impl GUID {
    /// Пословная сборка как инициализаторы `GUID` в C (`{f1, f2, f3, f4}`).
    pub const fn new(f1: u32, f2: u16, f3: u16, f4: [u8; 8]) -> Self {
        Self { f1, f2, f3, f4 }
    }
}

/// `extern const GUID IID_IUnknown` — значение из `loader/win32.c:3545-3549`.
pub const IID_IUnknown: GUID = GUID::new(
    0x0000_0000,
    0x0000,
    0x0000,
    [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);

/// `extern const GUID IID_IClassFactory` — значение из `loader/win32.c:3550-3554`.
pub const IID_IClassFactory: GUID = GUID::new(
    0x0000_0001,
    0x0000,
    0x0000,
    [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);

/// Реальное C-имя символа после макроса `#define IID_IUnknown MP_IID_IUnknown`.
pub const MP_IID_IUnknown: GUID = IID_IUnknown;

/// Реальное C-имя символа после макроса `#define IID_IClassFactory MP_IID_IClassFactory`.
pub const MP_IID_IClassFactory: GUID = IID_IClassFactory;

// =====================================================================
// Типы функций и vtable-структуры
// =====================================================================

/// C: `typedef long (*GETCLASSOBJECT)(GUID* clsid, const GUID* iid, void** ppv);`
/// (без `STDCALL` — в оригинале именно так).
pub type GETCLASSOBJECT =
    Option<unsafe extern "C" fn(*mut GUID, *const GUID, *mut *mut c_void) -> c_long>;

/// C: `struct IUnknown_vt { QueryInterface, AddRef, Release }` (все — `STDCALL`).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct IUnknown_vt {
    pub QueryInterface: Option<
        unsafe extern "C" fn(*mut IUnknown, *const GUID, *mut *mut c_void) -> c_long,
    >,
    pub AddRef: Option<unsafe extern "C" fn(*mut IUnknown) -> c_long>,
    pub Release: Option<unsafe extern "C" fn(*mut IUnknown) -> c_long>,
}

/// C: `typedef struct IUnknown { struct IUnknown_vt* vt; } IUnknown;`
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct IUnknown {
    pub vt: *mut IUnknown_vt,
}

/// C: `struct IClassFactory_vt { QueryInterface, AddRef, Release, CreateInstance }`.
/// Первые три — дословно те же сигнатуры, что в `IUnknown_vt`
/// (в оригинале `this` в них — `struct IUnknown*`, не `IClassFactory*`).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct IClassFactory_vt {
    pub QueryInterface: Option<
        unsafe extern "C" fn(*mut IUnknown, *const GUID, *mut *mut c_void) -> c_long,
    >,
    pub AddRef: Option<unsafe extern "C" fn(*mut IUnknown) -> c_long>,
    pub Release: Option<unsafe extern "C" fn(*mut IUnknown) -> c_long>,
    pub CreateInstance: Option<
        unsafe extern "C" fn(
            *mut IClassFactory,
            *mut IUnknown,
            *const GUID,
            *mut *mut c_void,
        ) -> c_long,
    >,
}

/// C: `struct IClassFactory { struct IClassFactory_vt* vt; };`
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct IClassFactory {
    pub vt: *mut IClassFactory_vt,
}

// =====================================================================
// Объявления функций (определения — win32.c, см. шапку модуля)
// =====================================================================

unsafe extern "C" {
    /// C: `int RegisterComClass(const GUID* clsid, GETCLASSOBJECT gcs);`
    pub fn RegisterComClass(clsid: *const GUID, gcs: GETCLASSOBJECT) -> c_int;

    /// C: `int UnregisterComClass(const GUID* clsid, GETCLASSOBJECT gcs);`
    pub fn UnregisterComClass(clsid: *const GUID, gcs: GETCLASSOBJECT) -> c_int;

    /// C (обе ветки WIN32_LOADER, с/без STDCALL):
    /// `long CoCreateInstance(GUID* rclsid, struct IUnknown* pUnkOuter,`
    /// `long dwClsContext, const GUID* riid, void** ppv);`
    /// NB: `rclsid` в оригинале — не-const `GUID*`, сохранено как есть.
    pub fn CoCreateInstance(
        rclsid: *mut GUID,
        pUnkOuter: *mut IUnknown,
        dwClsContext: c_long,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> c_long;

    /// C: `void* CoTaskMemAlloc(unsigned long cb);`
    pub fn CoTaskMemAlloc(cb: c_ulong) -> *mut c_void;

    /// C: `void CoTaskMemFree(void* cb);`
    pub fn CoTaskMemFree(cb: *mut c_void);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, size_of};

    fn offset<T>(base: &T, field: *const u8) -> usize {
        field as usize - base as *const T as usize
    }

    #[test]
    fn guid_layout() {
        assert_eq!(size_of::<GUID>(), 16);
        assert_eq!(align_of::<GUID>(), 4);
        let g = GUID::new(1, 2, 3, [4; 8]);
        assert_eq!(offset(&g, g.f4.as_ptr()), 8);
        assert_eq!(GUID::default(), GUID::new(0, 0, 0, [0; 8]));
    }

    #[test]
    fn iid_values_match_win32_c() {
        assert_eq!(IID_IUnknown.f1, 0x0000_0000);
        assert_eq!(IID_IClassFactory.f1, 0x0000_0001);
        for iid in [IID_IUnknown, IID_IClassFactory] {
            assert_eq!(iid.f2, 0);
            assert_eq!(iid.f3, 0);
            assert_eq!(iid.f4, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
        }
        assert_eq!(MP_IID_IUnknown, IID_IUnknown);
        assert_eq!(MP_IID_IClassFactory, IID_IClassFactory);
    }

    #[test]
    fn vtable_sizes() {
        let ptr = size_of::<*mut c_void>();
        assert_eq!(size_of::<IUnknown_vt>(), 3 * ptr);
        assert_eq!(size_of::<IClassFactory_vt>(), 4 * ptr);
        assert_eq!(size_of::<IUnknown>(), ptr);
        assert_eq!(size_of::<IClassFactory>(), ptr);
    }
}
