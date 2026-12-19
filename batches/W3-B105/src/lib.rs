//! W3-B105 — порт `xash3d/loader/wine/ldt.h` (92 строки, копия Wine LDT из MPlayer).
//!
//! Сопоставление с C:
//! - `enum seg_type` → [`seg_type`], `ldt_entry` / `ldt_copy_entry` →
//!   [`ldt_entry`] / [`ldt_copy_entry`] (`#[repr(C)]`, поля в исходном порядке;
//!   `unsigned long` → `c_ulong`, `int` → `c_int`).
//! - `#define`-константы (`LDT_SIZE`, `AHSHIFT`, `LDT_FLAGS_*`, …) → `pub const`.
//! - Макросы-вычисления → `pub const fn` со snake_case-именами
//!   ([`SELECTOR_TO_ENTRY`]/[`ENTRY_TO_SELECTOR`] и т.п. также экспортированы
//!   как `#[macro_export]`-макросы с исходными именами).
//! - Макросы, читающие глобальные `ldt_copy`/`ldt_flags_copy`, даны в двух
//!   видах: чистые `*_in`-варианты над срезами (безопасны, тестируемы) и
//!   `unsafe`-обёртки с теми же именами над extern-статиками.
//! - Пять функций (`LDT_BytesToEntry` и др.) и обе глобальные таблицы —
//!   extern-объявления: определений в этом дереве нет (см. NEEDS).
//! - Зависимости из `windef.h`, которых нет в самом `ldt.h` (типы `WORD`/
//!   `DWORD`/`LONG`/`SEGPTR`, `LOWORD`/`HIWORD`/`MAKELONG`/`SELECTOROF`/
//!   `OFFSETOF`) — локальные DEDUP-определения ниже следующими же именами.
//! - `PROCESS_Current()`/`PDB32_WIN32S_PROC` (макрос `W32S_APPLICATION`):
//!   в дереве отсутствуют, см. DEDUP-стабы и NEEDS в SUMMARY.md.

use std::ffi::c_void;
use std::os::raw::{c_int, c_long, c_ulong, c_ushort};

// ---------------------------------------------------------------------------
// DEDUP: типы и макросы из `loader/wine/windef.h` (строки 134–137, 224,
// 471–472, 478, 484–485). При слиянии с батчем windef.h импортировать оттуда,
// здесь не дублировать.
// ---------------------------------------------------------------------------

/// DEDUP (`windef.h:134`): `typedef unsigned short WORD;`
#[allow(non_camel_case_types)]
pub type WORD = c_ushort;

/// DEDUP (`windef.h:135`): `typedef unsigned long DWORD;`
///
/// На LP64 (Linux x86_64) `c_ulong` — 64 бита, как и `unsigned long` в C.
#[allow(non_camel_case_types)]
pub type DWORD = c_ulong;

/// DEDUP (`windef.h:137`): `typedef long LONG;`
#[allow(non_camel_case_types)]
pub type LONG = c_long;

/// DEDUP (`windef.h:224`): `typedef DWORD SEGPTR;`
#[allow(non_camel_case_types)]
pub type SEGPTR = DWORD;

/// DEDUP (`windef.h:471`): `#define LOWORD(l) ((WORD)(DWORD)(l))`
pub const fn loword(l: DWORD) -> WORD {
    l as WORD
}

/// DEDUP (`windef.h:472`): `#define HIWORD(l) ((WORD)((DWORD)(l) >> 16))`
pub const fn hiword(l: DWORD) -> WORD {
    (l >> 16) as WORD
}

/// DEDUP (`windef.h:484`): `#define SELECTOROF(ptr) (HIWORD(ptr))`
pub const fn selectorof(ptr: SEGPTR) -> WORD {
    hiword(ptr)
}

/// DEDUP (`windef.h:485`): `#define OFFSETOF(ptr) (LOWORD(ptr))`
pub const fn offsetof(ptr: SEGPTR) -> WORD {
    loword(ptr)
}

/// DEDUP (`windef.h:478`):
/// `#define MAKELONG(low,high) ((LONG)(((WORD)(low)) | (((DWORD)((WORD)(high))) << 16)))`
///
/// Оба аргумента сначала обрезаются до `WORD`, как в C.
pub const fn makelong(low: DWORD, high: DWORD) -> LONG {
    ((low as WORD) as DWORD | ((high as WORD) as DWORD) << 16) as LONG
}

// ---------------------------------------------------------------------------
// Типы из ldt.h
// ---------------------------------------------------------------------------

/// C: `enum seg_type { SEGMENT_DATA=0, SEGMENT_STACK=1, SEGMENT_CODE=2 };`
#[repr(C)]
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum seg_type {
    #[default]
    SEGMENT_DATA = 0,
    SEGMENT_STACK = 1,
    SEGMENT_CODE = 2,
}

/// C: настоящая запись LDT (`get_ldt_entry`/`set_ldt_entry`).
///
/// ```c
/// typedef struct {
///     unsigned long base;            // base address
///     unsigned long limit;           // segment limit (in pages or bytes)
///     int           seg_32bit;       // is segment 32-bit?
///     int           read_only;       // is segment read-only?
///     int           limit_in_pages;  // is the limit in pages or bytes?
///     enum seg_type type;            // segment type
/// } ldt_entry;
/// ```
#[repr(C)]
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ldt_entry {
    pub base: c_ulong,
    pub limit: c_ulong,
    pub seg_32bit: c_int,
    pub read_only: c_int,
    pub limit_in_pages: c_int,
    pub r#type: seg_type,
}

/// C: запись локальной копии LDT (base/limit или 0, если запись свободна).
#[repr(C)]
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ldt_copy_entry {
    pub base: c_ulong,
    pub limit: c_ulong,
}

// ---------------------------------------------------------------------------
// Константы из ldt.h
// ---------------------------------------------------------------------------

/// C: `#define LDT_SIZE 8192`
pub const LDT_SIZE: usize = 8192;

/// C: `#define AHSHIFT 3  /* don't change! */` (тип `u32` — для сдвигов в Rust).
pub const AHSHIFT: u32 = 3;

/// C: `#define AHINCR (1 << AHSHIFT)`
pub const AHINCR: c_int = 1 << AHSHIFT;

/// C: `#define LDT_FLAGS_TYPE 0x03 /* Mask for segment type */`
pub const LDT_FLAGS_TYPE: u8 = 0x03;

/// C: `#define LDT_FLAGS_READONLY 0x04 /* Segment is read-only (data) */`
pub const LDT_FLAGS_READONLY: u8 = 0x04;

/// C: `#define LDT_FLAGS_EXECONLY 0x04 /* Segment is execute-only (code) */`
///
/// Тот же бит 0x04, что у [`LDT_FLAGS_READONLY`], но другой смысл для code.
pub const LDT_FLAGS_EXECONLY: u8 = 0x04;

/// C: `#define LDT_FLAGS_32BIT 0x08 /* Segment is 32-bit (code or stack) */`
pub const LDT_FLAGS_32BIT: u8 = 0x08;

/// C: `#define LDT_FLAGS_BIG 0x10 /* Segment is big (limit is in pages) */`
pub const LDT_FLAGS_BIG: u8 = 0x10;

/// C: `#define LDT_FLAGS_ALLOCATED 0x80 /* Segment is allocated (no longer free) */`
pub const LDT_FLAGS_ALLOCATED: u8 = 0x80;

/// C: `#define FIRST_LDT_ENTRY_TO_ALLOC 17`
pub const FIRST_LDT_ENTRY_TO_ALLOC: c_int = 17;

/// C: `#define W32S_OFFSET 0x10000`
pub const W32S_OFFSET: DWORD = 0x10000;

// ---------------------------------------------------------------------------
// Чистая арифметика селекторов (макросы без глобального состояния)
// ---------------------------------------------------------------------------

/// C: `#define SELECTOR_TO_ENTRY(sel) (((int)(sel) & 0xffff) >> AHSHIFT)`
///
/// Селектор сначала маскируется 16 битами: результат всегда в `0..LDT_SIZE`.
pub const fn selector_to_entry(sel: c_int) -> c_int {
    (sel & 0xffff) >> AHSHIFT
}

/// C: `#define ENTRY_TO_SELECTOR(i) ((i) ? (((int)(i) << AHSHIFT) | 7) : 0)`
pub const fn entry_to_selector(i: c_int) -> c_int {
    if i != 0 {
        (i << AHSHIFT) | 7
    } else {
        0
    }
}

/// C: `#define IS_SELECTOR_SYSTEM(sel) (!((sel) & 4) || (SELECTOR_TO_ENTRY(sel) < FIRST_LDT_ENTRY_TO_ALLOC))`
///
/// Системный селектор: либо бит TI (4) сброшен (не LDT), либо запись ниже
/// [`FIRST_LDT_ENTRY_TO_ALLOC`] (не управляется Wine).
pub const fn is_selector_system(sel: c_int) -> bool {
    (sel & 4) == 0 || selector_to_entry(sel) < FIRST_LDT_ENTRY_TO_ALLOC
}

/// C: `#define PTR_SEG_OFF_TO_SEGPTR(seg,off) ((SEGPTR)MAKELONG(off,seg))`
pub const fn ptr_seg_off_to_segptr(seg: DWORD, off: DWORD) -> SEGPTR {
    makelong(off, seg) as SEGPTR
}

/// C: `#define PTR_SEG_OFF_TO_HUGEPTR(seg,off) PTR_SEG_OFF_TO_SEGPTR((seg) + (HIWORD(off) << AHSHIFT), LOWORD(off))`
pub const fn ptr_seg_off_to_hugeptr(seg: DWORD, off: DWORD) -> SEGPTR {
    ptr_seg_off_to_segptr(
        seg.wrapping_add((hiword(off) as DWORD) << AHSHIFT),
        loword(off) as DWORD,
    )
}

/// C: `#define W32S_APP2WINE(addr, offset) ((addr)? (DWORD)(addr) + (DWORD)(offset) : 0)`
pub const fn w32s_app2wine(addr: DWORD, offset: DWORD) -> DWORD {
    if addr != 0 {
        addr.wrapping_add(offset)
    } else {
        0
    }
}

/// C: `#define W32S_WINE2APP(addr, offset) ((addr)? (DWORD)(addr) - (DWORD)(offset) : 0)`
pub const fn w32s_wine2app(addr: DWORD, offset: DWORD) -> DWORD {
    if addr != 0 {
        addr.wrapping_sub(offset)
    } else {
        0
    }
}

/// Ядро C: `#define W32S_APPLICATION() (PROCESS_Current()->flags & PDB32_WIN32S_PROC)`
///
/// Чистый вариант над уже извлечёнными `flags` и маской: самих
/// `PROCESS_Current()`/`PDB32_WIN32S_PROC` в дереве нет (см. DEDUP-стабы ниже).
pub const fn w32s_application_from_flags(flags: DWORD, pdb32_win32s_proc: DWORD) -> DWORD {
    flags & pdb32_win32s_proc
}

// ---------------------------------------------------------------------------
// Чистые *_in-варианты макросов над `ldt_copy` / `ldt_flags_copy`
// ---------------------------------------------------------------------------

/// C: `#define IS_LDT_ENTRY_FREE(i) (!(ldt_flags_copy[(i)] & LDT_FLAGS_ALLOCATED))`
pub fn is_ldt_entry_free_in(flags: &[u8], i: usize) -> bool {
    flags[i] & LDT_FLAGS_ALLOCATED == 0
}

/// C: `#define IS_SELECTOR_FREE(sel) (IS_LDT_ENTRY_FREE(SELECTOR_TO_ENTRY(sel)))`
pub fn is_selector_free_in(flags: &[u8], sel: c_int) -> bool {
    is_ldt_entry_free_in(flags, selector_to_entry(sel) as usize)
}

/// C: `#define GET_SEL_BASE(sel) (ldt_copy[SELECTOR_TO_ENTRY(sel)].base)`
pub fn get_sel_base_in(copy: &[ldt_copy_entry], sel: c_int) -> c_ulong {
    copy[selector_to_entry(sel) as usize].base
}

/// C: `#define GET_SEL_LIMIT(sel) (ldt_copy[SELECTOR_TO_ENTRY(sel)].limit)`
pub fn get_sel_limit_in(copy: &[ldt_copy_entry], sel: c_int) -> c_ulong {
    copy[selector_to_entry(sel) as usize].limit
}

/// C: `#define GET_SEL_FLAGS(sel) (ldt_flags_copy[SELECTOR_TO_ENTRY(sel)])`
pub fn get_sel_flags_in(flags: &[u8], sel: c_int) -> u8 {
    flags[selector_to_entry(sel) as usize]
}

/// C: `#define PTR_SEG_OFF_TO_LIN(seg,off) ((void*)(GET_SEL_BASE(seg) + (unsigned int)(off)))`
pub fn ptr_seg_off_to_lin_in(copy: &[ldt_copy_entry], seg: c_int, off: u32) -> *mut c_void {
    get_sel_base_in(copy, seg)
        .wrapping_add(off as c_ulong) as *mut c_void
}

/// C: `#define PTR_SEG_TO_LIN(ptr) PTR_SEG_OFF_TO_LIN(SELECTOROF(ptr), OFFSETOF(ptr))`
/// (`ptr` — упакованный seg:off, т.е. [`SEGPTR`].)
pub fn ptr_seg_to_lin_in(copy: &[ldt_copy_entry], ptr: SEGPTR) -> *mut c_void {
    ptr_seg_off_to_lin_in(copy, selectorof(ptr) as c_int, offsetof(ptr) as u32)
}

/// C: `#define IS_SELECTOR_32BIT(sel) (IS_SELECTOR_SYSTEM(sel) || (GET_SEL_FLAGS(sel) & LDT_FLAGS_32BIT))`
///
/// Как и в C (`||`), при системном селекторе `flags` не читается.
pub fn is_selector_32bit_in(flags: &[u8], sel: c_int) -> bool {
    is_selector_system(sel) || get_sel_flags_in(flags, sel) & LDT_FLAGS_32BIT != 0
}

// ---------------------------------------------------------------------------
// DEDUP-стабы: `PROCESS_Current()` / `PDB32_WIN32S_PROC` / `PROCESS`
// (Wine `process.h`/`psp.h` в дереве отсутствуют; настоящее `struct` с полем
// `flags` и значение маски неизвестны — не выдумывались, см. NEEDS).
// ---------------------------------------------------------------------------

/// DEDUP-стаб: C-тип результата `PROCESS_Current()` в дереве не определён.
/// Здесь только поле `flags`, нужное макросу `W32S_APPLICATION()`;
/// layout настоящего Wine-`PROCESS` этим не утверждается.
#[repr(C)]
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PROCESS {
    pub flags: DWORD,
}

// ---------------------------------------------------------------------------
// Extern: функции и глобальные таблицы из ldt.h
// ---------------------------------------------------------------------------

unsafe extern "C" {
    /// C: `extern ldt_copy_entry ldt_copy[LDT_SIZE];`
    #[allow(non_snake_case)]
    pub static mut ldt_copy: [ldt_copy_entry; LDT_SIZE];

    /// C: `extern unsigned char ldt_flags_copy[LDT_SIZE];`
    #[allow(non_snake_case)]
    pub static mut ldt_flags_copy: [u8; LDT_SIZE];

    /// DEDUP-стаб: в C — `#define PDB32_WIN32S_PROC` (маска из отсутствующего
    /// `psp.h`, символа в оригинале нет). Объявлена extern-статикой только
    /// ради вида [`w32s_application`]; с оригинальным C-объектом не линкуется.
    #[allow(non_camel_case_types)]
    pub static PDB32_WIN32S_PROC: DWORD;

    /// DEDUP-стаб: `PROCESS_Current()` из отсутствующего в дереве Wine
    /// `process.h`. Реальное возвращаемое значение — настоящее `PROCESS` * .
    #[allow(non_snake_case)]
    pub fn PROCESS_Current() -> *mut PROCESS;

    /// C: `void LDT_BytesToEntry(const unsigned long *buffer, ldt_entry *content);`
    #[allow(non_snake_case)]
    pub fn LDT_BytesToEntry(buffer: *const c_ulong, content: *mut ldt_entry);

    /// C: `void LDT_EntryToBytes(unsigned long *buffer, const ldt_entry *content);`
    #[allow(non_snake_case)]
    pub fn LDT_EntryToBytes(buffer: *mut c_ulong, content: *const ldt_entry);

    /// C: `int LDT_GetEntry(int entry, ldt_entry *content);`
    #[allow(non_snake_case)]
    pub fn LDT_GetEntry(entry: c_int, content: *mut ldt_entry) -> c_int;

    /// C: `int LDT_SetEntry(int entry, const ldt_entry *content);`
    #[allow(non_snake_case)]
    pub fn LDT_SetEntry(entry: c_int, content: *const ldt_entry) -> c_int;

    /// C: `void LDT_Print(int start, int length);`
    #[allow(non_snake_case)]
    pub fn LDT_Print(start: c_int, length: c_int);
}

// ---------------------------------------------------------------------------
// Unsafe-обёртки над глобальными ldt_copy / ldt_flags_copy
// (те же C-макросы; требуют валидный индекс, как и оригинал на C)
// ---------------------------------------------------------------------------

/// C: `#define IS_LDT_ENTRY_FREE(i) (!(ldt_flags_copy[(i)] & LDT_FLAGS_ALLOCATED))`
///
/// # Safety
/// Как и в C: `i` должен быть валидным индексом (`0..LDT_SIZE`).
#[inline]
pub unsafe fn is_ldt_entry_free(i: c_int) -> bool {
    ldt_flags_copy[i as usize] & LDT_FLAGS_ALLOCATED == 0
}

/// C: `#define IS_SELECTOR_FREE(sel) (IS_LDT_ENTRY_FREE(SELECTOR_TO_ENTRY(sel)))`
///
/// # Safety
/// Читает глобальную `ldt_flags_copy`; см. [`is_ldt_entry_free`].
#[inline]
pub unsafe fn is_selector_free(sel: c_int) -> bool {
    is_ldt_entry_free(selector_to_entry(sel))
}

/// C: `#define GET_SEL_BASE(sel) (ldt_copy[SELECTOR_TO_ENTRY(sel)].base)`
///
/// # Safety
/// Читает глобальную `ldt_copy` (индекс из селектора всегда `0..LDT_SIZE`).
#[inline]
pub unsafe fn get_sel_base(sel: c_int) -> c_ulong {
    ldt_copy[selector_to_entry(sel) as usize].base
}

/// C: `#define GET_SEL_LIMIT(sel) (ldt_copy[SELECTOR_TO_ENTRY(sel)].limit)`
///
/// # Safety
/// Читает глобальную `ldt_copy`; см. [`get_sel_base`].
#[inline]
pub unsafe fn get_sel_limit(sel: c_int) -> c_ulong {
    ldt_copy[selector_to_entry(sel) as usize].limit
}

/// C: `#define GET_SEL_FLAGS(sel) (ldt_flags_copy[SELECTOR_TO_ENTRY(sel)])`
///
/// # Safety
/// Читает глобальную `ldt_flags_copy`; см. [`get_sel_base`].
#[inline]
pub unsafe fn get_sel_flags(sel: c_int) -> u8 {
    ldt_flags_copy[selector_to_entry(sel) as usize]
}

/// C: `#define IS_SELECTOR_32BIT(sel) (IS_SELECTOR_SYSTEM(sel) || (GET_SEL_FLAGS(sel) & LDT_FLAGS_32BIT))`
///
/// # Safety
/// Читает глобальную `ldt_flags_copy` для не-системных селекторов.
#[inline]
pub unsafe fn is_selector_32bit(sel: c_int) -> bool {
    is_selector_system(sel) || get_sel_flags(sel) & LDT_FLAGS_32BIT != 0
}

/// C: `#define PTR_SEG_OFF_TO_LIN(seg,off) ((void*)(GET_SEL_BASE(seg) + (unsigned int)(off)))`
///
/// # Safety
/// Читает глобальную `ldt_copy`; см. [`get_sel_base`].
#[inline]
pub unsafe fn ptr_seg_off_to_lin(seg: c_int, off: u32) -> *mut c_void {
    get_sel_base(seg).wrapping_add(off as c_ulong) as *mut c_void
}

/// C: `#define PTR_SEG_TO_LIN(ptr) PTR_SEG_OFF_TO_LIN(SELECTOROF(ptr), OFFSETOF(ptr))`
///
/// # Safety
/// Читает глобальную `ldt_copy`; см. [`get_sel_base`].
#[inline]
pub unsafe fn ptr_seg_to_lin(ptr: SEGPTR) -> *mut c_void {
    ptr_seg_off_to_lin(selectorof(ptr) as c_int, offsetof(ptr) as u32)
}

/// C: `#define W32S_APPLICATION() (PROCESS_Current()->flags & PDB32_WIN32S_PROC)`
///
/// # Safety
/// Как и в C: `PROCESS_Current()` должен вернуть валидный указатель
/// (разыменование без null-check, как в оригинале). Смысл/значение
/// `PDB32_WIN32S_PROC` в дереве не заданы — см. DEDUP-стабы и NEEDS.
#[inline]
pub unsafe fn w32s_application() -> DWORD {
    (*PROCESS_Current()).flags & PDB32_WIN32S_PROC
}

// ---------------------------------------------------------------------------
// Макросы с исходными C-именами (чистая арифметика; глобальные — функциями
// is_ldt_entry_free/get_sel_base/... и их *_in-вариантами выше)
// ---------------------------------------------------------------------------

/// C-макрос: `#define SELECTOR_TO_ENTRY(sel) (((int)(sel) & 0xffff) >> AHSHIFT)`
#[macro_export]
#[allow(non_snake_case)]
macro_rules! SELECTOR_TO_ENTRY {
    ($sel:expr) => {
        $crate::selector_to_entry($sel)
    };
}

/// C-макрос: `#define ENTRY_TO_SELECTOR(i) ((i) ? (((int)(i) << AHSHIFT) | 7) : 0)`
#[macro_export]
#[allow(non_snake_case)]
macro_rules! ENTRY_TO_SELECTOR {
    ($i:expr) => {
        $crate::entry_to_selector($i)
    };
}

/// C-макрос: `#define IS_SELECTOR_SYSTEM(sel) (!((sel) & 4) || (SELECTOR_TO_ENTRY(sel) < FIRST_LDT_ENTRY_TO_ALLOC))`
#[macro_export]
#[allow(non_snake_case)]
macro_rules! IS_SELECTOR_SYSTEM {
    ($sel:expr) => {
        $crate::is_selector_system($sel)
    };
}

/// C-макрос: `#define PTR_SEG_OFF_TO_SEGPTR(seg,off) ((SEGPTR)MAKELONG(off,seg))`
#[macro_export]
#[allow(non_snake_case)]
macro_rules! PTR_SEG_OFF_TO_SEGPTR {
    ($seg:expr, $off:expr) => {
        $crate::ptr_seg_off_to_segptr($seg, $off)
    };
}

/// C-макрос: `#define PTR_SEG_OFF_TO_HUGEPTR(seg,off) PTR_SEG_OFF_TO_SEGPTR((seg) + (HIWORD(off) << AHSHIFT), LOWORD(off))`
#[macro_export]
#[allow(non_snake_case)]
macro_rules! PTR_SEG_OFF_TO_HUGEPTR {
    ($seg:expr, $off:expr) => {
        $crate::ptr_seg_off_to_hugeptr($seg, $off)
    };
}

/// C-макрос: `#define W32S_APP2WINE(addr, offset) ((addr)? (DWORD)(addr) + (DWORD)(offset) : 0)`
#[macro_export]
#[allow(non_snake_case)]
macro_rules! W32S_APP2WINE {
    ($addr:expr, $offset:expr) => {
        $crate::w32s_app2wine($addr, $offset)
    };
}

/// C-макрос: `#define W32S_WINE2APP(addr, offset) ((addr)? (DWORD)(addr) - (DWORD)(offset) : 0)`
#[macro_export]
#[allow(non_snake_case)]
macro_rules! W32S_WINE2APP {
    ($addr:expr, $offset:expr) => {
        $crate::w32s_wine2app($addr, $offset)
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seg_type_discriminants() {
        assert_eq!(seg_type::SEGMENT_DATA as c_int, 0);
        assert_eq!(seg_type::SEGMENT_STACK as c_int, 1);
        assert_eq!(seg_type::SEGMENT_CODE as c_int, 2);
        assert_eq!(seg_type::default(), seg_type::SEGMENT_DATA);
    }

    #[test]
    fn entry_defaults_and_layout() {
        let e = ldt_entry::default();
        assert_eq!(e.base, 0);
        assert_eq!(e.limit, 0);
        assert_eq!(e.seg_32bit, 0);
        assert_eq!(e.read_only, 0);
        assert_eq!(e.limit_in_pages, 0);
        assert_eq!(e.r#type, seg_type::SEGMENT_DATA);

        let c = ldt_copy_entry { base: 0x1000, limit: 0xffff };
        assert_eq!(c.base, 0x1000);
        assert_eq!(c.limit, 0xffff);

        #[cfg(target_pointer_width = "64")]
        {
            // unsigned long = 8 байта: 2 поля + 3 int + enum(int) с паддингом.
            assert_eq!(std::mem::size_of::<ldt_entry>(), 32);
            assert_eq!(std::mem::size_of::<ldt_copy_entry>(), 16);
        }
    }

    #[test]
    fn constants() {
        assert_eq!(LDT_SIZE, 8192);
        assert_eq!(AHSHIFT, 3);
        assert_eq!(AHINCR, 8);
        assert_eq!(FIRST_LDT_ENTRY_TO_ALLOC, 17);
        assert_eq!(W32S_OFFSET, 0x10000);
        assert_eq!(LDT_FLAGS_TYPE, 0x03);
        assert_eq!(LDT_FLAGS_READONLY, 0x04);
        assert_eq!(LDT_FLAGS_EXECONLY, 0x04);
        assert_eq!(LDT_FLAGS_32BIT, 0x08);
        assert_eq!(LDT_FLAGS_BIG, 0x10);
        assert_eq!(LDT_FLAGS_ALLOCATED, 0x80);
    }

    #[test]
    fn selector_entry_roundtrip() {
        assert_eq!(selector_to_entry(0), 0);
        assert_eq!(entry_to_selector(0), 0);
        assert_eq!(entry_to_selector(1), 0x0f);
        assert_eq!(selector_to_entry(0xffff), 8191);
        // маска 16 бит: старшие биты отбрасываются до сдвига
        assert_eq!(selector_to_entry(0x1_0000 | 0x17), 2);
        let mut i = 1;
        while i < LDT_SIZE as c_int {
            assert_eq!(selector_to_entry(entry_to_selector(i)), i);
            i += 1;
        }
        assert_eq!(SELECTOR_TO_ENTRY!(0x17), 2);
        assert_eq!(ENTRY_TO_SELECTOR!(2), 0x17);
    }

    #[test]
    fn dedup_word_helpers() {
        assert_eq!(loword(0x1_2345_6789), 0x6789);
        assert_eq!(hiword(0x1_2345_6789), 0x2345);
        assert_eq!(makelong(0x20, 0x17), 0x0017_0020);
        // аргументы MAKELONG обрезаются до WORD
        assert_eq!(makelong(0x1_0020, 0x3_0017), 0x0017_0020);
        assert_eq!(selectorof(0x0017_0020), 0x17);
        assert_eq!(offsetof(0x0017_0020), 0x20);
    }

    #[test]
    fn segptr_packing() {
        assert_eq!(ptr_seg_off_to_segptr(0x17, 0x20), 0x0017_0020);
        // huge: HIWORD(0x10020)=1 -> seg 0x17 + (1<<3) = 0x1f, off = 0x20
        assert_eq!(ptr_seg_off_to_hugeptr(0x17, 0x1_0020), 0x001f_0020);
        assert_eq!(PTR_SEG_OFF_TO_SEGPTR!(0x17, 0x20), 0x0017_0020);
        assert_eq!(PTR_SEG_OFF_TO_HUGEPTR!(0x17, 0x1_0020), 0x001f_0020);
    }

    #[test]
    fn free_and_queriers_in() {
        let mut flags = [0u8; LDT_SIZE];
        flags[3] = LDT_FLAGS_ALLOCATED;
        flags[4] = 0x7f; // все биты, кроме ALLOCATED
        flags[20] = LDT_FLAGS_32BIT;

        assert!(!is_ldt_entry_free_in(&flags, 3));
        assert!(is_ldt_entry_free_in(&flags, 4));
        assert!(is_ldt_entry_free_in(&flags, 0));

        let sel3 = entry_to_selector(3);
        let sel20 = entry_to_selector(20);
        assert!(!is_selector_free_in(&flags, sel3));
        assert!(is_selector_free_in(&flags, sel20));
        assert_eq!(get_sel_flags_in(&flags, sel20), LDT_FLAGS_32BIT);

        let mut copy = [ldt_copy_entry::default(); LDT_SIZE];
        copy[2] = ldt_copy_entry { base: 0x1000, limit: 0xffff };
        let sel2 = entry_to_selector(2);
        assert_eq!(get_sel_base_in(&copy, sel2), 0x1000);
        assert_eq!(get_sel_limit_in(&copy, sel2), 0xffff);
        assert_eq!(get_sel_base_in(&copy, entry_to_selector(9)), 0);
    }

    #[test]
    fn lin_pointer_conversion() {
        let mut copy = [ldt_copy_entry::default(); LDT_SIZE];
        copy[2] = ldt_copy_entry { base: 0x1000, limit: 0xffff };
        let sel2 = entry_to_selector(2);

        let p = ptr_seg_off_to_lin_in(&copy, sel2, 0x20);
        assert_eq!(p as usize, 0x1020);

        let packed = ptr_seg_off_to_segptr(sel2 as DWORD, 0x20);
        let p2 = ptr_seg_to_lin_in(&copy, packed);
        assert_eq!(p2 as usize, 0x1020);

        // переход через границу DWORD не задан C-макросом: wrapping, как unsigned long
        let p3 = ptr_seg_off_to_lin_in(&copy, sel2, u32::MAX);
        assert_eq!(
            p3 as c_ulong,
            (0x1000 as c_ulong).wrapping_add(u32::MAX as c_ulong)
        );
    }

    #[test]
    fn system_and_32bit_selectors() {
        // entry 0, бит TI сброшен -> system
        assert!(is_selector_system(0));
        // entry 20 >= 17, бит 2 выставлен (0xA7 & 4) -> не system
        let sel20 = entry_to_selector(20);
        assert_eq!(sel20, 0xa7);
        assert!(!is_selector_system(sel20));
        // entry 20, но бит 2 сброшен (0xA3 & 4 == 0) -> system
        assert!(is_selector_system((20 << AHSHIFT) | 3));
        assert!(IS_SELECTOR_SYSTEM!(0));

        let mut flags = [0u8; LDT_SIZE];
        // system -> 32bit без чтения flags (даже на коротком срезе)
        assert!(is_selector_32bit_in(&flags[..4], 0));
        assert!(is_selector_32bit_in(&flags[..4], (20 << AHSHIFT) | 3));
        // LDT-селектор: решает только бит 32BIT
        assert!(!is_selector_32bit_in(&flags, sel20));
        flags[20] = LDT_FLAGS_32BIT;
        assert!(is_selector_32bit_in(&flags, sel20));
    }

    #[test]
    fn w32s_offset_macros() {
        assert_eq!(w32s_app2wine(0, W32S_OFFSET), 0);
        assert_eq!(w32s_app2wine(0x1000, W32S_OFFSET), 0x11000);
        assert_eq!(w32s_wine2app(0x11000, W32S_OFFSET), 0x1000);
        assert_eq!(w32s_wine2app(0, W32S_OFFSET), 0);
        let expect = (0x1000 as DWORD).wrapping_sub(0x2000 as DWORD);
        assert_eq!(w32s_wine2app(0x1000, 0x2000), expect);
        assert_eq!(W32S_APP2WINE!(0x1000, 0x10000), 0x11000);
        assert_eq!(W32S_WINE2APP!(0x11000, 0x10000), 0x1000);
    }

    #[test]
    fn w32s_application_core() {
        assert_eq!(w32s_application_from_flags(0xff, 0x02), 0x02);
        assert_eq!(w32s_application_from_flags(0xff, 0x00), 0x00);
        assert_eq!(w32s_application_from_flags(0x00, 0xff), 0x00);
    }
}
