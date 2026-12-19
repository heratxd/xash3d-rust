//! W3-B088 — порт `xash3d/loader/ldt_keeper.c` (290 строк) + `ldt_keeper.h`
//! (15 строк), MPlayer/Wine LDT keeper.
//!
//! Логика разбита так (по заданию батча):
//! - **реальная** (без ОС): чистая битовая логика дескрипторов —
//!   [`LDT_SEL`], битовые поля [`modify_ldt_ldt_s`] (геттеры/сеттеры с
//!   усечением как C-bitfield), [`LDT_EntryToBytes`], конверсия в Solaris
//!   `struct ssd`, сборка FS-дескриптора, последовательность fallback-ов
//!   `set_thread_area → modify_ldt`, ветки BSD/Solaris/OS2, оркестрация
//!   `Setup_LDT_Keeper`/`Restore_LDT_Keeper` (self-указатель TEB по `+0x18`,
//!   `prev_struct` в начале сегмента, порядок free/munmap);
//! - **конкретная Linux-реализация** [`LinuxLdtOs`] поверх [`LdtOs`]:
//!   `getpagesize` через `sysconf(_SC_PAGESIZE)`, `mmap`/`munmap` через
//!   libc FFI, `set_thread_area`/`modify_ldt` через libc `syscall()` (на i386
//!   `set_thread_area` — прямая libc-функция), BSD `i386_set_ldt` и Solaris
//!   `sysi86` на Linux возвращают `-1`, asm `mov %ax,%fs` — настоящий
//!   `core::arch::asm!` на x86_64, `install_kind` — рантайм-проба `uname()`.
//!   Дефолты трейта — безопасные «не поддерживается» (`-1`/`MAP_FAILED`),
//!   без паник. Прочие реализации (fake в тестах, будущие ОС) переопределяют
//!   нужные методы.
//!
//! Оригинальный инвариант из шапки C-файла сохранён как предупреждение:
//! LDT надо модифицировать до создания первого потока программы — в Rust
//! это ограничение вызывающего кода, а не типа.
//!
//! SAFETY: [`Setup_LDT_Keeper`]/[`Restore_LDT_Keeper`] — `unsafe`: работают
//! с сырыми указателями на сегмент, как C; валидность указателей из
//! [`LdtOs::mmap_anon_fs_segment`] — ответственность реализации трейта.

#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals)]

use std::os::raw::{c_char, c_int, c_long, c_ulong, c_void};
use std::ptr::null_mut;

// =====================================================================
// Константы из ldt_keeper.c
// =====================================================================

/// C: `MODIFY_LDT_CONTENTS_DATA` (не-Linux ветка; значение то же в ядре Linux).
pub const MODIFY_LDT_CONTENTS_DATA: u32 = 0;
/// C: `MODIFY_LDT_CONTENTS_STACK`.
pub const MODIFY_LDT_CONTENTS_STACK: u32 = 1;
/// C: `MODIFY_LDT_CONTENTS_CODE`.
pub const MODIFY_LDT_CONTENTS_CODE: u32 = 2;

/// C: `LDT_ENTRIES` (не-Linux ветка).
pub const LDT_ENTRIES: u32 = 8192;
/// C: `LDT_ENTRY_SIZE` (не-Linux ветка).
pub const LDT_ENTRY_SIZE: u32 = 8;

/// C: `TEB_SEL_IDX` — «from wine sources, it's the first free LDT entry»;
/// `#ifndef`-значение 17 (ветка `LDT_AUTO_ALLOC` для Apple/FreeBSD в C —
/// compile-time `auto_alloc` у [`install_bsd`], см. SUMMARY.md).
pub const TEB_SEL_IDX: u32 = 17;

/// C/kernel: `LDT_AUTO_ALLOC` (`-1`, «выдели сам» для `i386_set_ldt`).
/// dedup: то же значение в `<asm/ldt.h>`/BSD-заголовках — при интеграции
/// оставить одну константу.
pub const LDT_AUTO_ALLOC: c_int = -1;

/// C: `LDT_SEL(idx) ((idx) << 3 | 1 << 2 | 3)` — селектор уровня привилегий 3
/// (TI=1 бит 2, RPL=3). Возвращается `u32`.
#[allow(non_snake_case)]
pub const fn LDT_SEL(idx: u32) -> u32 {
    (idx << 3) | (1 << 2) | 3
}

/// snake_case алиас [`LDT_SEL`].
pub const fn ldt_sel(idx: u32) -> u32 {
    LDT_SEL(idx)
}

/// `(void*)-1` — `MAP_FAILED` из проверки `mmap_anon` в C.
/// Функция, а не `const`: int→ptr каст в `const` не везде стабилен.
pub fn map_failed() -> *mut c_void {
    -1_isize as *mut c_void
}

// =====================================================================
// Дескриптор LDT: struct modify_ldt_ldt_s (dedup)
// =====================================================================

/// C: `struct modify_ldt_ldt_s` (Linux-версия из `<asm/ldt.h>`-подобного
/// определения в C; не-Linux версия с `#pragma pack(4)` та же по полям).
///
/// integrator: dedup — поля совпадают с ядерным `struct user_desc`
/// (`<asm/ldt.h>`, он же аргумент `set_thread_area`/`modify_ldt`); при
/// интеграции с ядровым типом оставить один. Битовые поля C здесь — одно
/// слово `bitfields` (little-endian порядок C-bitfield: `seg_32bit`:1,
/// `contents`:2, `read_exec_only`:1, `limit_in_pages`:1,
/// `seg_not_present`:1, `useable`:1) с геттерами/сеттерами, усекающими
/// значение как C-bitfield.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct modify_ldt_ldt_s {
    pub entry_number: u32,
    pub base_addr: c_ulong,
    pub limit: u32,
    bitfields: u32,
}

/// dedup-алиас под Rust-стиль имени.
pub type ModifyLdtLdtS = modify_ldt_ldt_s;

impl modify_ldt_ldt_s {
    /// `memset(&array, 0, sizeof(array))` из C — тот же нулевой дескриптор.
    pub const fn new_zeroed() -> Self {
        Self {
            entry_number: 0,
            base_addr: 0,
            limit: 0,
            bitfields: 0,
        }
    }

    /// Поля FS-дескриптора из `Setup_LDT_Keeper` (C, строки 209-217):
    /// `base=fs_seg`, `entry=TEB_SEL_IDX`, `limit=base+pagesize-1`,
    /// `seg_32bit=1`, `read_exec_only=0`, `seg_not_present=0`,
    /// `contents=MODIFY_LDT_CONTENTS_DATA`, `limit_in_pages=0`.
    /// Усечения `limit` до `u32` — как C (`array.limit` — `unsigned int`).
    pub fn fs_segment_descriptor(base_addr: c_ulong, page_size: usize) -> Self {
        let mut d = Self::new_zeroed();
        d.base_addr = base_addr;
        d.entry_number = TEB_SEL_IDX;
        d.limit = base_addr
            .wrapping_add(page_size as c_ulong)
            .wrapping_sub(1) as u32;
        d.set_seg_32bit(1);
        d.set_read_exec_only(0);
        d.set_seg_not_present(0);
        d.set_contents(MODIFY_LDT_CONTENTS_DATA);
        d.set_limit_in_pages(0);
        d
    }

    /// `seg_32bit:1`.
    pub fn seg_32bit(&self) -> u32 {
        self.bitfields & 0b1
    }
    /// Запись `seg_32bit` с усечением до 1 бита (как C).
    pub fn set_seg_32bit(&mut self, v: u32) {
        self.bitfields = (self.bitfields & !0b1) | (v & 0b1);
    }

    /// `contents:2` (`MODIFY_LDT_CONTENTS_*`).
    pub fn contents(&self) -> u32 {
        (self.bitfields >> 1) & 0b11
    }
    /// Запись `contents` с усечением до 2 бит (как C).
    pub fn set_contents(&mut self, v: u32) {
        self.bitfields = (self.bitfields & !(0b11 << 1)) | ((v & 0b11) << 1);
    }

    /// `read_exec_only:1`.
    pub fn read_exec_only(&self) -> u32 {
        (self.bitfields >> 3) & 0b1
    }
    /// Запись `read_exec_only` с усечением до 1 бита.
    pub fn set_read_exec_only(&mut self, v: u32) {
        self.bitfields = (self.bitfields & !(0b1 << 3)) | ((v & 0b1) << 3);
    }

    /// `limit_in_pages:1`.
    pub fn limit_in_pages(&self) -> u32 {
        (self.bitfields >> 4) & 0b1
    }
    /// Запись `limit_in_pages` с усечением до 1 бита.
    pub fn set_limit_in_pages(&mut self, v: u32) {
        self.bitfields = (self.bitfields & !(0b1 << 4)) | ((v & 0b1) << 4);
    }

    /// `seg_not_present:1`.
    pub fn seg_not_present(&self) -> u32 {
        (self.bitfields >> 5) & 0b1
    }
    /// Запись `seg_not_present` с усечением до 1 бита.
    pub fn set_seg_not_present(&mut self, v: u32) {
        self.bitfields = (self.bitfields & !(0b1 << 5)) | ((v & 0b1) << 5);
    }

    /// `useable:1`.
    pub fn useable(&self) -> u32 {
        (self.bitfields >> 6) & 0b1
    }
    /// Запись `useable` с усечением до 1 бита.
    pub fn set_useable(&mut self, v: u32) {
        self.bitfields = (self.bitfields & !(0b1 << 6)) | ((v & 0b1) << 6);
    }

    /// Solaris-ветка C (`__svr4__`, строки 256-263): сборка `struct ssd`.
    /// Чистая битовая логика — реальная:
    /// `sel=LDT_SEL(TEB_SEL_IDX)`, `bo=base_addr`, `ls=limit-base_addr`,
    /// `acc1=((read_exec_only==0)<<1)|(contents<<2)|0xf0`, `acc2=0x4`.
    pub fn svr4_ssd(&self) -> Ssd {
        Ssd {
            sel: LDT_SEL(TEB_SEL_IDX) as u16,
            bo: self.base_addr,
            ls: (self.limit as c_ulong).wrapping_sub(self.base_addr),
            acc1: (((self.read_exec_only() == 0) as u8) << 1)
                | ((self.contents() as u8) << 2)
                | 0xf0,
            acc2: 0x4,
        }
    }
}

/// C (`__svr4__`): `struct ssd` для `sysi86(SI86DSCR, &ssd)` — минимальная
/// версия только с полями, присваиваемыми в `ldt_keeper.c`.
///
/// integrator: dedup — `ssd` определён в Solaris `<sys/segment.h>`; при
/// интеграции с системным типом оставить один (layout полей здесь подогнан
/// под присваивания C, не под ABI Solaris — сисколл за [`LdtOs`]).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ssd {
    pub sel: u16,
    pub bo: c_ulong,
    pub ls: c_ulong,
    pub acc1: u8,
    pub acc2: u8,
}

/// C-имя типа.
pub type ssd = Ssd;

// =====================================================================
// LDT_EntryToBytes — чистая логика, BSD/Apple ветка (C строки 169-181)
// =====================================================================

/// C: `LDT_EntryToBytes(unsigned long *buffer, const struct modify_ldt_ldt_s*)`
/// — пишет два `unsigned long` по указателю. Здесь возвращает `[c_ulong; 2]`
/// (тот же порядок слов). Дословно:
///
/// ```text
/// buffer[0] = ((base & 0x0000ffff) << 16) | (limit & 0x0ffff)
/// buffer[1] = (base & 0xff000000) | ((base & 0x00ff0000) >> 16)
///           | (limit & 0xf0000) | (contents << 10)
///           | ((read_exec_only == 0) << 9) | ((seg_32bit != 0) << 22)
///           | ((limit_in_pages != 0) << 23) | 0xf000
/// ```
///
/// Как в C: `seg_not_present` и `useable` не учитываются (`0xf000` —
/// P|DPL3|S всегда).
#[allow(non_snake_case)]
pub fn LDT_EntryToBytes(content: &modify_ldt_ldt_s) -> [c_ulong; 2] {
    let base = content.base_addr;
    let limit = content.limit as c_ulong;
    let w0 = ((base & 0x0000_ffff) << 16) | (limit & 0x0_ffff);
    let w1 = (base & 0xff00_0000)
        | ((base & 0x00ff_0000) >> 16)
        | (limit & 0xf_0000)
        | ((content.contents() as c_ulong) << 10)
        | (((content.read_exec_only() == 0) as c_ulong) << 9)
        | (((content.seg_32bit() != 0) as c_ulong) << 22)
        | (((content.limit_in_pages() != 0) as c_ulong) << 23)
        | 0xf000;
    [w0, w1]
}

/// snake_case алиас [`LDT_EntryToBytes`].
pub fn ldt_entry_to_bytes(content: &modify_ldt_ldt_s) -> [c_ulong; 2] {
    LDT_EntryToBytes(content)
}

// =====================================================================
// ldt_fs_t (ldt_keeper.h) + глобалы
// =====================================================================

/// C (`ldt_keeper.h`): `typedef struct { void* fs_seg; char* prev_struct; } ldt_fs_t;`
/// dedup: тип уникален для loader-а; помечен, т.к. при интеграции может
/// встретиться ещё один такой же в wine-обвязке.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct ldt_fs_t {
    pub fs_seg: *mut c_void,
    pub prev_struct: *mut c_char,
}

impl ldt_fs_t {
    /// Нулевой keeper (`fs_seg=NULL`, `prev_struct=NULL`).
    pub const fn new_null() -> Self {
        Self {
            fs_seg: null_mut(),
            prev_struct: null_mut(),
        }
    }
}

/// C (`ldt_keeper.h`): `extern void *fs_seg;` / (`ldt_keeper.c:184`) `void* fs_seg=0;`
/// Глобал сегмента; присваивается в [`Setup_LDT_Keeper`], в
/// [`Restore_LDT_Keeper`] в C не сбрасывается — сохранено как есть.
pub static mut fs_seg: *mut c_void = null_mut();

/// C (`ldt_keeper.c:114`): `static unsigned int fs_ldt = TEB_SEL_IDX;`
/// Текущий индекс LDT-записи FS (меняется при `LDT_AUTO_ALLOC` и OS/2).
static mut FS_LDT: u32 = TEB_SEL_IDX;

/// Текущее значение C-глобала `fs_ldt`.
pub unsafe fn current_fs_ldt() -> u32 {
    FS_LDT
}

/// C (`ldt_keeper.c:184`): геттер глобала `fs_seg`.
pub unsafe fn get_fs_seg() -> *mut c_void {
    fs_seg
}

// =====================================================================
// Трейт ОС: дефолты «не поддерживается» (-1/MAP_FAILED, без паник);
// конкретная Linux-реализация — LinuxLdtOs ниже
// =====================================================================

/// Выбор compile-time ветки установки дескриптора в C
/// (`__linux__` / BSD+Apple / `__svr4__` / `__OS2__`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LdtInstallKind {
    /// Linux: `set_thread_area`, fallback `modify_ldt(0x1, ...)`.
    Linux,
    /// NetBSD/FreeBSD/OpenBSD/DragonFly/Apple: `LDT_EntryToBytes` + `i386_set_ldt`.
    BsdApple,
    /// Solaris: `sysi86(SI86DSCR, &ssd)`.
    Svr4,
    /// OS/2: `fs_ldt = (uintptr_t)fs_seg >> 16`.
    Os2,
}

/// ОС-стык для LDT keeper-а. Дефолты не паникуют: возвращают «не
/// поддерживается» (`-1`), константное `4096` для размера страницы и
/// `MAP_FAILED` для mmap — вызывающий код C-веток проверяет `< 0` /
/// `== MAP_FAILED`, как в оригинале. Конкретная реализация под Linux —
/// [`LinuxLdtOs`]; логика поверх трейта (последовательности, биты,
/// обработка ошибок) — реальная, см. функции ниже.
pub trait LdtOs {
    /// C: `getpagesize()`. Дефолт: `4096`.
    fn get_page_size(&self) -> usize {
        4096
    }

    /// C: `mmap_anon(NULL, page_size, PROT_READ|PROT_WRITE, MAP_PRIVATE, 0)`.
    /// Должен вернуть `MAP_FAILED` ([`map_failed`]) при ошибке — как `mmap`.
    /// Дефолт: [`map_failed`].
    fn mmap_anon_fs_segment(&self, _page_size: usize) -> *mut c_void {
        map_failed()
    }

    /// C: `munmap(fs_seg, getpagesize())`. Дефолт: `-1` (не поддерживается).
    fn munmap_fs_segment(&self, _addr: *mut c_void, _page_size: usize) -> c_int {
        -1
    }

    /// C (Linux): `syscall(SYS_set_thread_area, &array)`. Дефолт: `-1`.
    fn set_thread_area(&self, _desc: *mut modify_ldt_ldt_s) -> c_int {
        -1
    }

    /// C (Linux fallback): `syscall(SYS_modify_ldt, 0x1, &array, sizeof(...))`.
    /// Дефолт: `-1`.
    fn modify_ldt(&self, _func: c_int, _desc: *mut modify_ldt_ldt_s, _byte_count: usize) -> c_int {
        -1
    }

    /// C (BSD/Apple): `i386_set_ldt(entry, (union descriptor*)d, 1)`.
    /// Дефолт (и на Linux в [`LinuxLdtOs`]): `-1`.
    fn i386_set_ldt(&self, _entry_number: c_int, _desc: &[c_ulong; 2], _count: c_int) -> c_int {
        -1
    }

    /// C (Solaris): `sysi86(SI86DSCR, &ssd)`. Дефолт (и на Linux): `-1`.
    fn sysi86_dscr(&self, _descriptor: &Ssd) -> c_int {
        -1
    }

    /// C: inline asm `movl %0,%%eax; movw %%ax,%%fs` с селектором [`LDT_SEL`].
    /// Дефолт: no-op (на x86_64 [`LinuxLdtOs`] грузит настоящий `%fs`).
    fn setup_fs_segment(&self, _selector: u32) {}

    /// Какая compile-time ветка C активна на целевой ОС. Дефолт — по
    /// `cfg!(target_os)` (Linux → [`LdtInstallKind::Linux`], иначе BSD/Apple).
    fn install_kind(&self) -> LdtInstallKind {
        if cfg!(target_os = "linux") {
            LdtInstallKind::Linux
        } else if cfg!(target_os = "solaris") || cfg!(target_os = "illumos") {
            LdtInstallKind::Svr4
        } else {
            LdtInstallKind::BsdApple
        }
    }

    /// C: `USE_LDT_AA` — только Apple/FreeBSD с `LDT_AUTO_ALLOC`.
    /// По умолчанию `false` (реальное значение, не стаб).
    fn bsd_auto_alloc(&self) -> bool {
        false
    }

    /// C (Apple): предупреждение при отсутствии `DYLD_BIND_AT_LAUNCH`
    /// (`mp_msg(MSGT_LOADER, MSGL_WARN, ...)`). По умолчанию no-op.
    fn warn_dyld_bind_at_launch(&self) {}
}

// =====================================================================
// Конкретная Linux-реализация LdtOs (libc FFI, без внешних крейтов)
// =====================================================================

/// `SYS_modify_ldt`: x86_64 = 154, i386 = 123 (`<asm/unistd_64.h>` /
/// `<asm/unistd_32.h>`; значение 123 действительно только на i386), на
/// прочих архитектурах LDT нет — `-1`.
#[cfg(target_arch = "x86_64")]
pub const SYS_MODIFY_LDT: c_long = 154;
/// См. [`SYS_MODIFY_LDT`].
#[cfg(target_arch = "x86")]
pub const SYS_MODIFY_LDT: c_long = 123;
/// См. [`SYS_MODIFY_LDT`].
#[cfg(not(any(target_arch = "x86_64", target_arch = "x86")))]
pub const SYS_MODIFY_LDT: c_long = -1;

/// `SYS_set_thread_area`: x86_64 = 205, i386 = 243; `-1`, где LDT нет.
#[cfg(target_arch = "x86_64")]
pub const SYS_SET_THREAD_AREA: c_long = 205;
/// См. [`SYS_SET_THREAD_AREA`].
#[cfg(target_arch = "x86")]
pub const SYS_SET_THREAD_AREA: c_long = 243;
/// См. [`SYS_SET_THREAD_AREA`].
#[cfg(not(any(target_arch = "x86_64", target_arch = "x86")))]
pub const SYS_SET_THREAD_AREA: c_long = -1;

/// glibc `_SC_PAGESIZE` (enum `confname.h` на Linux/glibc).
#[cfg(target_os = "linux")]
pub const SC_PAGESIZE_LINUX: c_int = 30;

#[cfg(target_os = "linux")]
mod linux_ffi {
    use super::*;
    use std::os::raw::c_char;

    /// `struct utsname` (Linux/glibc: 6×`[65]c_char`).
    #[repr(C)]
    pub struct UtsName {
        pub sysname: [c_char; 65],
        pub nodename: [c_char; 65],
        pub release: [c_char; 65],
        pub version: [c_char; 65],
        pub machine: [c_char; 65],
        pub domainname: [c_char; 65],
    }

    extern "C" {
        pub fn sysconf(name: c_int) -> c_long;
        pub fn mmap(
            addr: *mut c_void,
            length: usize,
            prot: c_int,
            flags: c_int,
            fd: c_int,
            offset: c_long,
        ) -> *mut c_void;
        pub fn munmap(addr: *mut c_void, length: usize) -> c_int;
        /// glibc `long syscall(long num, ...)` — варargs FFI.
        pub fn syscall(num: c_long, ...) -> c_long;
        pub fn uname(buf: *mut UtsName) -> c_int;
        /// glibc предоставляет `set_thread_area` только на i386 (на x86_64
        /// символа в libc нет — там вызов идёт через `syscall(205)`).
        #[cfg(target_arch = "x86")]
        pub fn set_thread_area(u: *mut modify_ldt_ldt_s) -> c_int;
    }
}

/// Конкретная реализация [`LdtOs`] для Linux (x86/x86_64 — полный путь,
/// прочие архитектуры/ОС — безопасные `-1`/`4096`).
///
/// - `get_page_size` — `sysconf(_SC_PAGESIZE)` (30 на glibc/Linux);
/// - `mmap_anon_fs_segment` — libc `mmap(NULL, len, PROT_READ|PROT_WRITE,
///   MAP_PRIVATE|MAP_ANONYMOUS, -1, 0)`, при ошибке `MAP_FAILED`;
/// - `set_thread_area` — на i386 прямая libc-функция `set_thread_area`,
///   на x86_64 — `syscall(SYS_set_thread_area=205, desc)` (libc-функции
///   `set_thread_area` в x86_64-glibc нет); как в C — `syscall()`, не asm;
/// - `modify_ldt` — `syscall(SYS_modify_ldt, func, desc, byte_count)`
///   (154 на x86_64, 123 на i386 — см. [`SYS_MODIFY_LDT`]);
/// - `i386_set_ldt`/`sysi86_dscr` — `-1` (BSD/Solaris-сисколлы на Linux
///   отсутствуют; вызывающие ветки C проверяют `< 0`);
/// - `setup_fs_segment` — настоящий сегментный загруз `movw %ax,%fs`
///   через `core::arch::asm!` на `target_arch="x86_64"`, no-op иначе.
///   ВНИМАНИЕ: грузит `%fs` текущего потока настоящим селектором —
///   вызывающий обязан передать валидный дескриптор (как C, до потоков);
/// - `install_kind` — рантайм-проба `uname()`: `sysname` «Linux» →
///   [`LdtInstallKind::Linux`], Darwin/*BSD* → `BsdApple`, «SunOS» →
///   `Svr4`; при неудаче `uname` — fallback по `cfg!(target_os)`
///   (соответствует compile-time `#ifdef` в C).
#[derive(Debug, Clone, Copy, Default)]
pub struct LinuxLdtOs;

/// Алиас под альтернативный порядок слов.
pub type LdtOsLinux = LinuxLdtOs;

impl LinuxLdtOs {
    /// Пустая реализация (все вызовы — в libc, состояния нет).
    pub const fn new() -> Self {
        Self
    }
}

impl LdtOs for LinuxLdtOs {
    fn get_page_size(&self) -> usize {
        #[cfg(target_os = "linux")]
        {
            let v = unsafe { linux_ffi::sysconf(SC_PAGESIZE_LINUX) };
            if v > 0 {
                return v as usize;
            }
        }
        4096
    }

    fn mmap_anon_fs_segment(&self, page_size: usize) -> *mut c_void {
        #[cfg(target_os = "linux")]
        {
            // Linux: PROT_READ=1, PROT_WRITE=2, MAP_PRIVATE=0x02,
            // MAP_ANONYMOUS=0x20 (как mmap_anon из C: MAP_PRIVATE без ANON
            // в MPlayer-обёртке — здесь явный ANON с fd=-1, семантика та же).
            const PROT_READ_WRITE: c_int = 1 | 2;
            const MAP_PRIVATE_ANON: c_int = 0x02 | 0x20;
            return unsafe {
                linux_ffi::mmap(null_mut(), page_size, PROT_READ_WRITE, MAP_PRIVATE_ANON, -1, 0)
            };
        }
        #[allow(unreachable_code)]
        map_failed()
    }

    fn munmap_fs_segment(&self, addr: *mut c_void, page_size: usize) -> c_int {
        #[cfg(target_os = "linux")]
        {
            return unsafe { linux_ffi::munmap(addr, page_size) };
        }
        #[allow(unreachable_code)]
        -1
    }

    fn set_thread_area(&self, desc: *mut modify_ldt_ldt_s) -> c_int {
        // i386: glibc экспортирует set_thread_area напрямую.
        #[cfg(all(target_os = "linux", target_arch = "x86"))]
        {
            return unsafe { linux_ffi::set_thread_area(desc) };
        }
        // x86_64 и прочие Linux: через syscall(205); где LDT нет — -1.
        #[cfg(target_os = "linux")]
        {
            if SYS_SET_THREAD_AREA < 0 {
                return -1;
            }
            return unsafe {
                linux_ffi::syscall(SYS_SET_THREAD_AREA, desc as usize as c_long) as c_int
            };
        }
        #[allow(unreachable_code)]
        -1
    }

    fn modify_ldt(&self, func: c_int, desc: *mut modify_ldt_ldt_s, byte_count: usize) -> c_int {
        #[cfg(target_os = "linux")]
        {
            if SYS_MODIFY_LDT < 0 {
                return -1;
            }
            return unsafe {
                linux_ffi::syscall(
                    SYS_MODIFY_LDT,
                    func as c_long,
                    desc as usize as c_long,
                    byte_count as c_long,
                ) as c_int
            };
        }
        #[allow(unreachable_code)]
        -1
    }

    /// На Linux BSD-сисколла нет — всегда `-1` (документированный Err-путь
    /// вызывающих веток: проверка `ret < 0`).
    fn i386_set_ldt(&self, _entry_number: c_int, _desc: &[c_ulong; 2], _count: c_int) -> c_int {
        -1
    }

    /// На Linux Solaris `sysi86` нет — всегда `-1`.
    fn sysi86_dscr(&self, _descriptor: &Ssd) -> c_int {
        -1
    }

    fn setup_fs_segment(&self, selector: u32) {
        // C: movl %0,%%eax; movw %%ax,%%fs — здесь настоящий asm на x86_64.
        #[cfg(target_arch = "x86_64")]
        unsafe {
            core::arch::asm!(
                "movw %ax, %fs",
                in("ax") selector as u16,
                options(att_syntax, nostack)
            );
        }
        #[cfg(not(target_arch = "x86_64"))]
        let _ = selector; // без x86_64 сегментный регистр так не грузится: no-op
    }

    fn install_kind(&self) -> LdtInstallKind {
        #[cfg(target_os = "linux")]
        {
            let mut uts = std::mem::MaybeUninit::<linux_ffi::UtsName>::uninit();
            if unsafe { linux_ffi::uname(uts.as_mut_ptr()) } == 0 {
                let uts = unsafe { uts.assume_init() };
                let end = uts
                    .sysname
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(uts.sysname.len());
                let bytes: Vec<u8> = uts.sysname[..end].iter().map(|&c| c as u8).collect();
                match std::str::from_utf8(&bytes) {
                    Ok("Linux") => return LdtInstallKind::Linux,
                    Ok("Darwin") | Ok("FreeBSD") | Ok("NetBSD") | Ok("OpenBSD")
                    | Ok("DragonFly") => return LdtInstallKind::BsdApple,
                    Ok("SunOS") => return LdtInstallKind::Svr4,
                    _ => {}
                }
            }
        }
        // Fallback = compile-time ветки C (`#ifdef __linux__` и т.д.).
        if cfg!(target_os = "linux") {
            LdtInstallKind::Linux
        } else if cfg!(target_os = "solaris") || cfg!(target_os = "illumos") {
            LdtInstallKind::Svr4
        } else {
            LdtInstallKind::BsdApple
        }
    }
}

// =====================================================================
// Установка по веткам (реальные последовательности поверх LdtOs)
// =====================================================================

/// Linux-ветка C (строки 218-231): сначала `set_thread_area`, при ошибке —
/// `modify_ldt(0x1, &array, sizeof(array))`. Возвращает `true`, если хоть
/// один вызов успешен. `perror`/`printf` из C остаются на реализации трейта.
pub fn install_linux<Os: LdtOs>(os: &Os, desc: &mut modify_ldt_ldt_s) -> bool {
    // C stderr-строка "set_thread_area" при ret<0 — на стороне LdtOs.
    let ret = os.set_thread_area(desc as *mut modify_ldt_ldt_s);
    if ret < 0 {
        let ret = os.modify_ldt(
            0x1,
            desc as *mut modify_ldt_ldt_s,
            std::mem::size_of::<modify_ldt_ldt_s>(),
        );
        if ret < 0 {
            // C: perror("modify_ldt"); printf("Couldn't install fs segment, expect segfault\n");
            return false;
        }
    }
    true
}

/// BSD/Apple-ветка C (строки 232-253): `LDT_EntryToBytes` + `i386_set_ldt`.
/// При `auto_alloc` (C `USE_LDT_AA`) запись — [`LDT_AUTO_ALLOC`], а
/// вернувшийся индекс пишется обратно в `desc.entry_number` и глобал
/// `fs_ldt` (усечение `ret` до `u32` — как C `unsigned int`).
/// Возвращает `ret` как есть; вызывающий (в C) при `ret < 0` только
/// печатает предупреждения и продолжает.
pub fn install_bsd<Os: LdtOs>(
    os: &Os,
    desc: &mut modify_ldt_ldt_s,
    auto_alloc: bool,
) -> c_int {
    let words = LDT_EntryToBytes(desc);
    let entry = if auto_alloc {
        LDT_AUTO_ALLOC
    } else {
        desc.entry_number as c_int
    };
    let ret = os.i386_set_ldt(entry, &words, 1);
    if auto_alloc {
        desc.entry_number = ret as u32;
        // SAFETY: запись глобала; вызов вне крит. секции — как C.
        unsafe {
            FS_LDT = ret as u32;
        }
    }
    ret
}

/// Solaris-ветка C (строки 254-268): `sysi86(SI86DSCR, &ssd)` с
/// дескриптором из [`modify_ldt_ldt_s::svr4_ssd`]. Возвращает `ret`;
/// в C при `ret < 0` только `perror`/`printf`, выполнение продолжается.
pub fn install_svr4<Os: LdtOs>(os: &Os, desc: &modify_ldt_ldt_s) -> c_int {
    let descriptor = desc.svr4_ssd();
    os.sysi86_dscr(&descriptor)
}

/// OS/2-ветка C (строка 271): `fs_ldt = (uintptr_t)fs_seg >> 16`
/// (flat-адрес в индекс селектора; усечение до `u32` как C `unsigned int`).
/// Возвращает новый `fs_ldt`.
///
/// # Safety
/// Пишет глобал `FS_LDT` — вызывающий отвечает за синхронизацию (в C —
/// до создания первого потока).
pub unsafe fn install_os2(fs_seg_addr: usize) -> u32 {
    FS_LDT = (fs_seg_addr >> 16) as u32;
    FS_LDT
}

/// C (строки 122-130): `Setup_FS_Segment` — загрузить `LDT_SEL(fs_ldt)` в `%fs`
/// (сама asm-операция — за [`LdtOs::setup_fs_segment`]).
///
/// # Safety
/// Читает глобал `FS_LDT`; вызывающий отвечает за синхронизацию.
pub unsafe fn Setup_FS_Segment<Os: LdtOs>(os: &Os) {
    let selector = LDT_SEL(FS_LDT);
    os.setup_fs_segment(selector);
}

/// snake_case алиас [`Setup_FS_Segment`].
///
/// # Safety
/// См. [`Setup_FS_Segment`].
pub unsafe fn setup_fs_segment<Os: LdtOs>(os: &Os) {
    Setup_FS_Segment(os)
}

/// C (строки 137-164, блок `#if 0` — в оригинале выключен): `LDT_Modify` —
/// `int $0x80` с `__NR_modify_ldt`, count захардкожен `16`
/// (`sizeof(*ptr)` с точки зрения ядра), параметр `count` игнорируется;
/// при `res >= 0` вернуть `res`, иначе `errno = -res; return -1`
/// (здесь: вернуть `-1`, установка `errno` — за реализацией [`LdtOs::modify_ldt`]).
///
/// # Safety
/// Передаёт сырой `ptr` в ОС-вызов трейта.
pub unsafe fn LDT_Modify<Os: LdtOs>(
    os: &Os,
    func: c_int,
    ptr: *mut modify_ldt_ldt_s,
    _count: c_ulong,
) -> c_int {
    let res: c_long = os.modify_ldt(func, ptr, 16) as c_long;
    if res >= 0 {
        res as c_int
    } else {
        -1
    }
}

/// snake_case алиас [`LDT_Modify`].
///
/// # Safety
/// См. [`LDT_Modify`].
pub unsafe fn ldt_modify<Os: LdtOs>(
    os: &Os,
    func: c_int,
    ptr: *mut modify_ldt_ldt_s,
    count: c_ulong,
) -> c_int {
    LDT_Modify(os, func, ptr, count)
}

// =====================================================================
// Setup_LDT_Keeper / Restore_LDT_Keeper
// =====================================================================

/// C (строки 186-280): `Setup_LDT_Keeper` — выделить страницу под FS-сегмент,
/// установить LDT-запись веткой целевой ОС, загрузить `%fs`, поставить
/// `prev_struct` (8 байт) первым словом сегмента.
///
/// Отличия от C (вынужденные, см. SUMMARY.md):
/// - аллокации keeper-а/`prev_struct` — `Box` (malloc-fail ветка C
///   `if (!ldt_fs) return NULL` недостижима; `prev_struct` в C не проверяется);
/// - `mmap`/установка/asm — за [`LdtOs`], `perror`/`printf`/`mp_msg` из C —
///   на реализации трейта;
/// - при провале Linux-ветки C возвращает `NULL`, не освобождая
///   `ldt_fs` и сегмент (утечка) — сохранено (`mem::forget`).
///
/// # Safety
/// Пишет по указателям сегмента (`+0x18` self-указатель, первое слово) —
/// указатель обязан быть валидным диапазоном в `page_size` байт, как
/// обещает [`LdtOs::mmap_anon_fs_segment`]; пишет глобалы `fs_seg`/`FS_LDT`.
pub unsafe fn Setup_LDT_Keeper<Os: LdtOs>(os: &Os) -> *mut ldt_fs_t {
    let mut keeper = Box::new(ldt_fs_t::new_null());

    // C (Apple): getenv("DYLD_BIND_AT_LAUNCH") == NULL → mp_msg WARN.
    if matches!(os.install_kind(), LdtInstallKind::BsdApple) {
        os.warn_dyld_bind_at_launch();
    }

    let page_size = os.get_page_size();
    let seg = os.mmap_anon_fs_segment(page_size);
    keeper.fs_seg = seg;
    fs_seg = seg;
    if seg == map_failed() {
        // C: perror(...); free(ldt_fs); return NULL;  (Box-дроп == free)
        return null_mut();
    }
    // C: *(void**)((char*)ldt_fs->fs_seg+0x18) = ldt_fs->fs_seg;  (TEB self)
    *((seg as *mut u8).add(0x18) as *mut *mut c_void) = seg;

    let mut array = modify_ldt_ldt_s::fs_segment_descriptor(seg as c_ulong, page_size);

    match os.install_kind() {
        LdtInstallKind::Linux => {
            if !install_linux(os, &mut array) {
                // C: perror("modify_ldt"); printf(...); return NULL;
                //    — без free/munmap: keeper и сегмент утекают, как в оригинале.
                std::mem::forget(keeper);
                return null_mut();
            }
        }
        LdtInstallKind::BsdApple => {
            // C: при ret<0 только perror/printf (и подсказка про USER_LDT) — продолжается.
            let _ = install_bsd(os, &mut array, os.bsd_auto_alloc());
        }
        LdtInstallKind::Svr4 => {
            // C: при sysi86<0 только perror/printf — продолжается.
            let _ = install_svr4(os, &array);
        }
        LdtInstallKind::Os2 => {
            let _ = install_os2(seg as usize);
        }
    }

    Setup_FS_Segment(os);

    // C: ldt_fs->prev_struct = malloc(8); *(void**)array.base_addr = prev_struct;
    let prev = Box::into_raw(Box::new([0u8; 8])) as *mut c_char;
    keeper.prev_struct = prev;
    *(array.base_addr as *mut *mut c_char) = prev;

    Box::into_raw(keeper)
}

/// snake_case алиас [`Setup_LDT_Keeper`].
///
/// # Safety
/// См. [`Setup_LDT_Keeper`].
pub unsafe fn setup_ldt_keeper<Os: LdtOs>(os: &Os) -> *mut ldt_fs_t {
    Setup_LDT_Keeper(os)
}

/// C (строки 282-290): `Restore_LDT_Keeper` — если `NULL` или
/// `fs_seg == 0`, ничего не делать; иначе освободить `prev_struct`,
/// `munmap(fs_seg, getpagesize())`, занулить `fs_seg`, освободить keeper.
///
/// # Safety
/// `ldt_fs` должен быть указателем от [`Setup_LDT_Keeper`] (и не освобождён
/// ранее); глобал `fs_seg` при этом в C не сбрасывается — не сбрасываем.
pub unsafe fn Restore_LDT_Keeper<Os: LdtOs>(os: &Os, ldt_fs: *mut ldt_fs_t) {
    if ldt_fs.is_null() || (*ldt_fs).fs_seg.is_null() {
        return;
    }
    // C: free(ldt_fs->prev_struct);
    let prev = (*ldt_fs).prev_struct;
    if !prev.is_null() {
        drop(Box::from_raw(prev as *mut [u8; 8]));
    }
    // C: munmap((char*)ldt_fs->fs_seg, getpagesize()); ldt_fs->fs_seg = 0;
    let seg = (*ldt_fs).fs_seg;
    let page_size = os.get_page_size();
    os.munmap_fs_segment(seg, page_size);
    (*ldt_fs).fs_seg = null_mut();
    // C: free(ldt_fs);
    drop(Box::from_raw(ldt_fs));
}

/// snake_case алиас [`Restore_LDT_Keeper`].
///
/// # Safety
/// См. [`Restore_LDT_Keeper`].
pub unsafe fn restore_ldt_keeper<Os: LdtOs>(os: &Os, ldt_fs: *mut ldt_fs_t) {
    Restore_LDT_Keeper(os, ldt_fs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::sync::Mutex;

    // Глобалы FS_LDT/fs_seg общие на все тесты — сериализуем setup-тесты.
    static LOCK: Mutex<()> = Mutex::new(());

    #[derive(Debug)]
    struct FakeOs {
        page_size: usize,
        mmap_ptr: *mut c_void,
        kind: LdtInstallKind,
        auto_alloc: bool,
        set_ret: c_int,
        modify_ret: c_int,
        i386_ret: c_int,
        sysi86_ret: c_int,
        calls: RefCell<Vec<String>>,
    }

    impl FakeOs {
        fn new(kind: LdtInstallKind) -> Self {
            Self {
                page_size: 4096,
                mmap_ptr: null_mut(),
                kind,
                auto_alloc: false,
                set_ret: 0,
                modify_ret: 0,
                i386_ret: 0,
                sysi86_ret: 0,
                calls: RefCell::new(Vec::new()),
            }
        }
        fn with_buffer(&mut self) {
            let buf = Box::leak(Box::new([0u8; 4096]));
            self.mmap_ptr = buf.as_mut_ptr() as *mut c_void;
        }
        fn calls(&self) -> Vec<String> {
            self.calls.borrow().clone()
        }
        fn log(&self, s: String) {
            self.calls.borrow_mut().push(s);
        }
    }

    impl LdtOs for FakeOs {
        fn get_page_size(&self) -> usize {
            self.page_size
        }
        fn mmap_anon_fs_segment(&self, page_size: usize) -> *mut c_void {
            self.log(format!("mmap:{}", page_size));
            self.mmap_ptr
        }
        fn munmap_fs_segment(&self, addr: *mut c_void, page_size: usize) -> c_int {
            self.log(format!("munmap:{:p}:{}", addr, page_size));
            0
        }
        fn set_thread_area(&self, desc: *mut modify_ldt_ldt_s) -> c_int {
            self.log(format!("set_thread_area entry={}", unsafe {
                (*desc).entry_number
            }));
            self.set_ret
        }
        fn modify_ldt(
            &self,
            func: c_int,
            _desc: *mut modify_ldt_ldt_s,
            byte_count: usize,
        ) -> c_int {
            self.log(format!("modify_ldt:{}:{}", func, byte_count));
            self.modify_ret
        }
        fn i386_set_ldt(&self, entry: c_int, desc: &[c_ulong; 2], count: c_int) -> c_int {
            self.log(format!("i386_set_ldt:{}:{}:{:x},{:x}", entry, count, desc[0], desc[1]));
            self.i386_ret
        }
        fn sysi86_dscr(&self, d: &Ssd) -> c_int {
            self.log(format!("sysi86 sel={} acc1={:#x} acc2={}", d.sel, d.acc1, d.acc2));
            self.sysi86_ret
        }
        fn setup_fs_segment(&self, selector: u32) {
            self.log(format!("setup_fs:{}", selector));
        }
        fn install_kind(&self) -> LdtInstallKind {
            self.kind
        }
        fn bsd_auto_alloc(&self) -> bool {
            self.auto_alloc
        }
    }

    fn reset_globals() {
        unsafe {
            FS_LDT = TEB_SEL_IDX;
            fs_seg = null_mut();
        }
    }

    #[test]
    fn ldt_sel_values() {
        // 17<<3 | 1<<2 | 3 = 136+7 = 143 (0x8f); 0 → 7.
        assert_eq!(LDT_SEL(17), 143);
        assert_eq!(LDT_SEL(0), 7);
        assert_eq!(ldt_sel(42), 343);
        assert_eq!(TEB_SEL_IDX, 17);
        assert_eq!(MODIFY_LDT_CONTENTS_DATA, 0);
        assert_eq!(MODIFY_LDT_CONTENTS_STACK, 1);
        assert_eq!(MODIFY_LDT_CONTENTS_CODE, 2);
        assert_eq!(LDT_ENTRIES, 8192);
        assert_eq!(LDT_ENTRY_SIZE, 8);
        assert_eq!(LDT_AUTO_ALLOC, -1);
        assert_eq!(map_failed() as usize, usize::MAX);
    }

    #[test]
    fn descriptor_bitfields_truncate() {
        let mut d = modify_ldt_ldt_s::new_zeroed();
        assert_eq!(d, modify_ldt_ldt_s::default());
        d.set_seg_32bit(0xFF);
        d.set_contents(0xFF);
        d.set_read_exec_only(5);
        d.set_limit_in_pages(3);
        d.set_seg_not_present(3);
        d.set_useable(1);
        assert_eq!(d.seg_32bit(), 1);
        assert_eq!(d.contents(), 3);
        assert_eq!(d.read_exec_only(), 1);
        assert_eq!(d.limit_in_pages(), 1);
        assert_eq!(d.seg_not_present(), 1);
        assert_eq!(d.useable(), 1);
        // Порядок C-bitfield: bit0 seg_32, bits1-2 contents, bit3 rexec,
        // bit4 pages, bit5 not_present, bit6 useable → 1+6+8+16+32+64 = 127.
        assert_eq!(d.bitfields, 0b111_1111);
    }

    #[test]
    fn fs_segment_descriptor_fields() {
        let d = modify_ldt_ldt_s::fs_segment_descriptor(0x1000, 4096);
        assert_eq!(d.entry_number, TEB_SEL_IDX);
        assert_eq!(d.base_addr, 0x1000);
        assert_eq!(d.limit, 0x1FFF);
        assert_eq!(d.seg_32bit(), 1);
        assert_eq!(d.read_exec_only(), 0);
        assert_eq!(d.seg_not_present(), 0);
        assert_eq!(d.contents(), MODIFY_LDT_CONTENTS_DATA);
        assert_eq!(d.limit_in_pages(), 0);
        assert_eq!(d.useable(), 0);
    }

    #[test]
    fn entry_to_bytes_known_vector() {
        let mut d = modify_ldt_ldt_s::new_zeroed();
        d.base_addr = 0x1234_5678;
        d.limit = 0xA_BCDE;
        d.set_contents(MODIFY_LDT_CONTENTS_CODE); // 2
        d.set_read_exec_only(0);
        d.set_seg_32bit(1);
        d.set_limit_in_pages(1);
        d.set_seg_not_present(1); // C эту штуку игнорирует
        d.set_useable(1); // и эту тоже
        let w = LDT_EntryToBytes(&d);
        // w0 = 0x5678<<16 | 0xBCDE; w1 = 0x12000000|0x34|0xA0000|(2<<10)|(1<<9)|(1<<22)|(1<<23)|0xf000
        assert_eq!(w[0] as u32, 0x5678_BCDE);
        assert_eq!(w[1] as u32, 0x12CA_FA34);
        assert_eq!(ldt_entry_to_bytes(&d), w);
    }

    #[test]
    fn entry_to_bytes_zero_flags() {
        let mut d = modify_ldt_ldt_s::new_zeroed();
        d.base_addr = 0x1000;
        d.limit = 0x1FFF;
        d.set_read_exec_only(1); // бит 9 очищается
        let w = ldt_entry_to_bytes(&d);
        assert_eq!(w[0] as u32, 0x1000_1FFF);
        assert_eq!(w[1] as u32, 0xF000);
    }

    #[test]
    fn svr4_ssd_conversion() {
        let d = modify_ldt_ldt_s::fs_segment_descriptor(0x1000, 4096);
        let s = d.svr4_ssd();
        assert_eq!(s.sel, LDT_SEL(TEB_SEL_IDX) as u16); // 143
        assert_eq!(s.bo, 0x1000);
        assert_eq!(s.ls, 0xFFF);
        // acc1 = ((read_exec==0)<<1)|(contents<<2)|0xf0 = 0x2|0xf0
        assert_eq!(s.acc1, 0xf2);
        assert_eq!(s.acc2, 0x4);
    }

    #[test]
    fn linux_fallback_sequence() {
        let os = FakeOs {
            set_ret: -1,
            modify_ret: 0,
            ..FakeOs::new(LdtInstallKind::Linux)
        };
        let mut d = modify_ldt_ldt_s::fs_segment_descriptor(0x2000, 4096);
        assert!(install_linux(&os, &mut d));
        let calls = os.calls();
        assert_eq!(calls.len(), 2);
        assert!(calls[0].starts_with("set_thread_area entry=17"), "{calls:?}");
        assert_eq!(
            calls[1],
            format!(
                "modify_ldt:1:{}",
                std::mem::size_of::<modify_ldt_ldt_s>()
            )
        );
    }

    #[test]
    fn linux_both_fail() {
        let os = FakeOs {
            set_ret: -1,
            modify_ret: -1,
            ..FakeOs::new(LdtInstallKind::Linux)
        };
        let mut d = modify_ldt_ldt_s::new_zeroed();
        assert!(!install_linux(&os, &mut d));
        assert_eq!(os.calls().len(), 2);
    }

    #[test]
    fn bsd_auto_alloc_updates_fs_ldt() {
        let _g = LOCK.lock().unwrap();
        reset_globals();
        let os = FakeOs {
            i386_ret: 42,
            ..FakeOs::new(LdtInstallKind::BsdApple)
        };
        let mut d = modify_ldt_ldt_s::fs_segment_descriptor(0x3000, 4096);
        let ret = install_bsd(&os, &mut d, true);
        assert_eq!(ret, 42);
        assert_eq!(d.entry_number, 42);
        assert_eq!(unsafe { current_fs_ldt() }, 42);
        let calls = os.calls();
        assert!(
            calls[0].starts_with("i386_set_ldt:-1:1:"),
            "{calls:?}"
        );
        // Не-auto путь: entry из дескриптора.
        let ret = install_bsd(&os, &mut d, false);
        assert_eq!(ret, 42);
        assert!(os.calls()[1].starts_with("i386_set_ldt:42:1:"), "{:?}", os.calls());
        reset_globals();
    }

    #[test]
    fn os2_selector_index() {
        let _g = LOCK.lock().unwrap();
        reset_globals();
        let v = unsafe { install_os2(0x1234_5000) };
        assert_eq!(v, 0x1234);
        assert_eq!(unsafe { current_fs_ldt() }, 0x1234);
        reset_globals();
    }

    #[test]
    fn setup_and_restore_linux() {
        let _g = LOCK.lock().unwrap();
        reset_globals();
        let mut os = FakeOs::new(LdtInstallKind::Linux);
        os.with_buffer();
        let seg = os.mmap_ptr;
        let keeper = unsafe { Setup_LDT_Keeper(&os) };
        assert!(!keeper.is_null());
        unsafe {
            assert_eq!((*keeper).fs_seg, seg);
            assert_eq!(get_fs_seg(), seg);
            // TEB self-указатель по +0x18.
            let self_ptr = *((seg as *const u8).add(0x18) as *const *mut c_void);
            assert_eq!(self_ptr, seg);
            // Первое слово сегмента == prev_struct (malloc(8)).
            let prev = *((seg as *const u8) as *const *mut c_char);
            assert_eq!(prev, (*keeper).prev_struct);
            assert!(!prev.is_null());
        }
        let calls = os.calls();
        assert_eq!(calls[0], "mmap:4096");
        assert_eq!(calls[1], "set_thread_area entry=17");
        assert_eq!(calls[2], format!("setup_fs:{}", LDT_SEL(TEB_SEL_IDX)));
        assert_eq!(calls.len(), 3);
        unsafe { Restore_LDT_Keeper(&os, keeper) };
        let calls = os.calls();
        assert_eq!(calls.len(), 4);
        assert!(
            calls[3].starts_with(&format!("munmap:{seg:p}:4096")),
            "{calls:?}"
        );
        reset_globals();
    }

    #[test]
    fn setup_mmap_failure_returns_null() {
        let _g = LOCK.lock().unwrap();
        reset_globals();
        let mut os = FakeOs::new(LdtInstallKind::Linux);
        os.mmap_ptr = map_failed();
        let keeper = unsafe { Setup_LDT_Keeper(&os) };
        assert!(keeper.is_null());
        assert_eq!(os.calls(), vec!["mmap:4096".to_string()]);
        reset_globals();
    }

    #[test]
    fn setup_linux_install_failure_returns_null_without_fs() {
        let _g = LOCK.lock().unwrap();
        reset_globals();
        let mut os = FakeOs {
            set_ret: -1,
            modify_ret: -1,
            ..FakeOs::new(LdtInstallKind::Linux)
        };
        os.with_buffer();
        let keeper = unsafe { Setup_LDT_Keeper(&os) };
        assert!(keeper.is_null());
        // До Setup_FS_Segment не дошло: нет setup_fs в логе.
        assert!(os.calls().iter().all(|c| !c.starts_with("setup_fs")));
        reset_globals();
    }

    #[test]
    fn setup_bsd_failure_still_returns_keeper() {
        let _g = LOCK.lock().unwrap();
        reset_globals();
        // C: BSD-ветка при ret<0 только печатает и продолжает до Setup_FS_Segment.
        let mut os = FakeOs {
            i386_ret: -1,
            ..FakeOs::new(LdtInstallKind::BsdApple)
        };
        os.with_buffer();
        let keeper = unsafe { Setup_LDT_Keeper(&os) };
        assert!(!keeper.is_null());
        assert!(os.calls().iter().any(|c| c.starts_with("setup_fs:")));
        unsafe { Restore_LDT_Keeper(&os, keeper) };
        reset_globals();
    }

    #[test]
    fn setup_svr4_failure_still_returns_keeper() {
        let _g = LOCK.lock().unwrap();
        reset_globals();
        let mut os = FakeOs {
            sysi86_ret: -1,
            ..FakeOs::new(LdtInstallKind::Svr4)
        };
        os.with_buffer();
        let keeper = unsafe { Setup_LDT_Keeper(&os) };
        assert!(!keeper.is_null());
        assert!(os.calls().iter().any(|c| c.starts_with("sysi86 sel=143 acc1=0xf2")));
        assert!(os.calls().iter().any(|c| c.starts_with("setup_fs:")));
        unsafe { Restore_LDT_Keeper(&os, keeper) };
        reset_globals();
    }

    #[test]
    fn ldt_modify_dead_code_hardcodes_16() {
        let os_ok = FakeOs {
            modify_ret: 7,
            ..FakeOs::new(LdtInstallKind::Linux)
        };
        let mut d = modify_ldt_ldt_s::new_zeroed();
        let r = unsafe { LDT_Modify(&os_ok, 1, &mut d, 999) };
        assert_eq!(r, 7);
        assert_eq!(os_ok.calls()[0], "modify_ldt:1:16");

        let os_err = FakeOs {
            modify_ret: -5,
            ..FakeOs::new(LdtInstallKind::Linux)
        };
        let r = unsafe { ldt_modify(&os_err, 1, &mut d, 0) };
        assert_eq!(r, -1);
    }

    #[test]
    fn restore_null_and_zero_are_noop() {
        let os = FakeOs::new(LdtInstallKind::Linux);
        unsafe { Restore_LDT_Keeper(&os, null_mut()) };
        let zeroed = Box::into_raw(Box::new(ldt_fs_t::new_null()));
        unsafe { Restore_LDT_Keeper(&os, zeroed) };
        // Как в C: при fs_seg==0 keeper не освобождается (утечка одной Box в тесте).
        assert!(os.calls().is_empty());
    }

    // --- Реальная Linux-реализация (cfg(unix/linux)): только безопасные
    // вызовы. set_thread_area/modify_ldt/setup_fs_segment НЕ дёргаем:
    // они меняют %fs/LDT текущего потока и убьют тестовый процесс. ---

    #[test]
    #[cfg(all(unix, target_os = "linux"))]
    fn linux_page_size_and_mmap_smoke() {
        let os = LinuxLdtOs::new();
        let ps = os.get_page_size();
        assert!(ps >= 4096 && ps.is_power_of_two(), "page_size={ps}");
        let p = os.mmap_anon_fs_segment(ps);
        assert!(!p.is_null() && p != map_failed(), "mmap={p:p}");
        unsafe {
            *(p as *mut u8) = 0xAB;
            assert_eq!(*(p as *const u8), 0xAB);
        }
        assert_eq!(os.munmap_fs_segment(p, ps), 0);
    }

    #[test]
    #[cfg(all(unix, target_os = "linux"))]
    fn linux_install_kind_and_unsupported_syscalls() {
        let os = LinuxLdtOs::new();
        // uname(): sysname == "Linux" на этой платформе.
        assert_eq!(os.install_kind(), LdtInstallKind::Linux);
        assert!(!os.bsd_auto_alloc());
        // BSD/Solaris-сисколлов на Linux нет: документированный -1.
        assert_eq!(os.i386_set_ldt(17, &[0, 0], 1), -1);
        assert_eq!(os.sysi86_dscr(&Ssd::default()), -1);
    }

    #[test]
    #[cfg(all(unix, target_os = "linux", target_arch = "x86_64"))]
    fn linux_fs_asm_codegen_linked() {
        // asm!("movw %ax, %fs", in("ax") ..) только компилируем/линкуем (берём fn-ptr,
        // не вызываем): вызов с фейковым селектором мгновенно уронит поток.
        let f: fn(&LinuxLdtOs, u32) = <LinuxLdtOs as LdtOs>::setup_fs_segment;
        assert_ne!(f as usize, 0);
        std::hint::black_box(f);
        // Номера сисколлов x86_64 по <asm/unistd_64.h> (не i386-значения!).
        assert_eq!(SYS_MODIFY_LDT, 154);
        assert_eq!(SYS_SET_THREAD_AREA, 205);
    }
}
