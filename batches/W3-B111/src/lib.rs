//! Порт `xash3d/loader/wine/objbase.h` (22 строки) — COM-база из Wine loader.
//!
//! Оригинал (комментарий в C: «from objbase.h needed for ve_vfw.c»):
//! только `enum tagCOINIT` и три объявления функций
//! (`CoInitialize`/`CoInitializeEx`/`CoUninitialize`), тел в заголовке нет.
//! Определения живут в `xash3d/loader/win32.c` (4066+) и здесь не
//! воспроизводятся: функции объявлены блоком `extern "C"`.
//!
//! Инварианты оригинала:
//! - `STDCALL` (`__attribute__((__stdcall__))`, строки 6-8) на
//!   x86_64-Linux — no-op, сворачивается в обычный `extern "C"`
//!   (как в портах W3-B082/W3-B087). На 32-битной Windows-цели
//!   интегратору понадобится `extern "stdcall"` — см. NEEDS.
//! - Второй параметр `CoInitializeEx` в оригинале — `DWORD dwCoinit`,
//!   а не `COINIT`: сохранено как есть. Комбинации флагов `COINIT_*`
//!   в C передаются кастом в `DWORD`.
//! - Типы `DWORD`/`HRESULT`/`LPVOID` приходят из подключаемого
//!   `windef.h` (см. алиасы ниже); в zero-deps крейте они заведены
//!   локально и помечены `integrator: dedup`.

#![allow(non_camel_case_types, dead_code)]

use std::os::raw::{c_long, c_ulong, c_void};

// =====================================================================
// Типы из `windef.h` — integrator: dedup
// =====================================================================

/// integrator: dedup — C: `typedef unsigned long DWORD;`
/// (`wine/windef.h:135`). На LP64-Linux это `c_ulong` (8 байт),
/// как компилируется сам loader; на границе к 32-битной MS DLL
/// Win32-`DWORD` — `u32`, см. NEEDS в SUMMARY.md.
pub type DWORD = c_ulong;

/// integrator: dedup — C: `typedef long LONG;` (`wine/windef.h:138`).
/// Нужен только как звено определения `HRESULT` ниже.
pub type LONG = c_long;

/// integrator: dedup — C: `typedef LONG HRESULT;` (`wine/windef.h:173`).
pub type HRESULT = LONG;

/// integrator: dedup — C: `typedef VOID *LPVOID;` (`wine/windef.h:211`,
/// `VOID` — `void`, там же `:131`).
pub type LPVOID = *mut c_void;

// =====================================================================
// COINIT — `typedef enum tagCOINIT { ... } COINIT;`
// =====================================================================

/// C-enum имеет представление `int` (`c_int`, 4 байта); значения —
/// битовые флаги, в C их комбинируют (`COINIT_MULTITHREADED |
/// COINIT_DISABLE_OLE1DDE`) и кастят в `DWORD` для `CoInitializeEx`.
/// Порядок вариантов — как в оригинале (строки 12-15).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum COINIT {
    /// C: `COINIT_APARTMENTTHREADED = 0x2`.
    COINIT_APARTMENTTHREADED = 0x2,
    /// C: `COINIT_MULTITHREADED = 0x0`.
    COINIT_MULTITHREADED = 0x0,
    /// C: `COINIT_DISABLE_OLE1DDE = 0x4`.
    COINIT_DISABLE_OLE1DDE = 0x4,
    /// C: `COINIT_SPEED_OVER_MEMORY = 0x8`.
    COINIT_SPEED_OVER_MEMORY = 0x8,
}

// =====================================================================
// Объявления функций (определения — `loader/win32.c:4066+`)
// =====================================================================

extern "C" {
    /// C: `HRESULT STDCALL CoInitialize(LPVOID pvReserved);`
    pub fn CoInitialize(pvReserved: LPVOID) -> HRESULT;

    /// C: `HRESULT STDCALL CoInitializeEx(LPVOID pvReserved, DWORD dwCoinit);`
    /// NB: второй параметр в оригинале — `DWORD`, не `COINIT`.
    pub fn CoInitializeEx(pvReserved: LPVOID, dwCoinit: DWORD) -> HRESULT;

    /// C: `void STDCALL CoUninitialize(void);`
    pub fn CoUninitialize();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, size_of};
    use std::os::raw::c_int;

    #[test]
    fn coinit_discriminants_exact() {
        assert_eq!(COINIT::COINIT_APARTMENTTHREADED as i32, 0x2);
        assert_eq!(COINIT::COINIT_MULTITHREADED as i32, 0x0);
        assert_eq!(COINIT::COINIT_DISABLE_OLE1DDE as i32, 0x4);
        assert_eq!(COINIT::COINIT_SPEED_OVER_MEMORY as i32, 0x8);
    }

    #[test]
    fn coinit_is_c_int_sized() {
        // C-enum на целевой платформе — `int`.
        assert_eq!(size_of::<COINIT>(), size_of::<c_int>());
        assert_eq!(align_of::<COINIT>(), align_of::<c_int>());
    }

    #[test]
    fn coinit_flags_compose_as_dword() {
        // Как в C: комбинация флагов кастуется в `DWORD dwCoinit`.
        let mta = (COINIT::COINIT_MULTITHREADED as DWORD)
            | (COINIT::COINIT_DISABLE_OLE1DDE as DWORD);
        assert_eq!(mta, 0x0 | 0x4);
        let sta = (COINIT::COINIT_APARTMENTTHREADED as DWORD)
            | (COINIT::COINIT_SPEED_OVER_MEMORY as DWORD);
        assert_eq!(sta, 0x2 | 0x8);
    }

    #[test]
    fn windef_aliases_match_host_long_types() {
        assert_eq!(size_of::<DWORD>(), size_of::<c_ulong>());
        assert_eq!(size_of::<HRESULT>(), size_of::<c_long>());
        assert_eq!(size_of::<LONG>(), size_of::<c_long>());
        assert_eq!(size_of::<LPVOID>(), size_of::<usize>());
    }
}
