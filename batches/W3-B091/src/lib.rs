//! Порт `xash3d/loader/mmap_anon.c` (84 строки) + `mmap_anon.h` (26 строк)
//! — совместимый anonymous `mmap` (из MPlayer loader).
//!
//! Логика оригинала:
//! 1. `flags = (flags & ~MAP_SHARED) | MAP_PRIVATE` — shared-анонимные
//!    маппинги запрещены на всех платформах: Linux даёт `EINVAL`, если
//!    анонимному `mmap` не передан `MAP_PRIVATE` (комментарий в C —
//!    «From loader/ext.c»).
//! 2. BSD-стиль (`MAP_ANONYMOUS` доступен): `mmap(addr, len, prot,
//!    flags | MAP_ANONYMOUS, -1, offset)`.
//! 3. SysV-стиль (нет `MAP_ANONYMOUS`): `fd = open("/dev/zero", O_RDWR)`,
//!    при `fd < 0` — `perror("Cannot open /dev/zero ...")` и `return NULL`,
//!    иначе `mmap(addr, len, prot, flags, fd, offset)`, затем `close(fd)`.
//!
//! Системные вызовы — за локальным трейтом [`MmapBackend`]: чистая логика
//! (нормализация flags, выбор стиля, ветка ошибки открытия,
//! size/align-проверки) поверх него покрыта тестами на моке, а на
//! Linux/unix есть реальный [`LinuxMmapBackend`] — `extern "C"` FFI
//! в libc (`mmap`/`munmap`/`mprotect`/`open`/`close`/`perror`/`sysconf`)
//! без внешних крейтов.
//!
//! C-условия компиляции (`#if defined(MAP_SHARED) && defined(MAP_PRIVATE)`,
//! `#ifdef MAP_ANONYMOUS`, фолбэк `MAP_ANON -> MAP_ANONYMOUS`) в Rust —
//! входные данные интегратора: константы [`MmapConsts`] и стиль
//! [`AnonStyle`] он берёт из libc/`cfg` целевой платформы.

#![allow(non_camel_case_types, dead_code)]

use std::ffi::{c_int, c_void};
use std::ptr;

// --- dedup: минимальные типы (канон — libc / types.rs мейн-крейта) ---

/// integrator: dedup — C: `off_t` (`<sys/types.h>`). На Linux/BSD 64-бит.
/// В мейн-крейте заменить на `libc::off_t`.
pub type OffT = i64;

/// integrator: dedup — C: `int prot` (PROT_READ/WRITE/EXEC из `<sys/mman.h>`).
/// В мейн-крейте заменить на `libc::c_int`.
pub type Prot = c_int;

/// integrator: dedup — C: `int flags` (MAP_* из `<sys/mman.h>`).
/// В мейн-крейте заменить на `libc::c_int`.
pub type MmapFlags = c_int;

/// integrator: dedup — C: `void *` результата `mmap`.
/// В мейн-крейте заменить на `libc::c_void`.
pub type MmapPtr = *mut c_void;

// --- mmap_anon.h / mmap_anon.c: константы ---

/// C: SysV-путь открывает именно этот дескриптор (`open("/dev/zero", O_RDWR)`).
pub const DEV_ZERO_PATH: &str = "/dev/zero";

/// C: точный префикс в `perror(...)` при неудачном открытии `/dev/zero`
/// (оригинал добавляет через `perror` ещё `: <strerror(errno)>`).
pub const OPEN_DEV_ZERO_ERROR_PREFIX: &str =
    "Cannot open /dev/zero for READ+WRITE. Check permissions! error: ";

/// integrator: dedup — дефолтный размер страницы (sysconf `_SC_PAGESIZE`
/// на Linux x86_64/aarch64 и macOS). Реальный размер интегратор обязан
/// брать из `sysconf`/`getpagesize()`; константа — только фолбэк.
pub const PAGE_SIZE_DEFAULT: usize = 4096;

/// C: `MAP_FAILED` — сентинел ошибки `mmap`, `((void *)-1)` (не `NULL`!).
pub fn map_failed() -> MmapPtr {
    usize::MAX as MmapPtr
}

/// C: `ptr == MAP_FAILED`.
pub fn is_map_failed(ptr: MmapPtr) -> bool {
    ptr as usize == usize::MAX
}

// --- dedup: платформенные константы MAP_* (канон — libc) ---

/// integrator: dedup — значения `MAP_SHARED` / `MAP_PRIVATE` /
/// `MAP_ANONYMOUS` из `<sys/mman.h>` целевой платформы в одном месте.
/// Порт не хардкодит значения в логику: интегратор собирает эту структуру
/// из libc-констант под свой таргет (Linux: 0x01/0x02/0x20, macOS:
/// 0x01/0x02/0x1000, Windows в оригинале не поддерживается).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MmapConsts {
    pub shared: MmapFlags,
    pub private: MmapFlags,
    pub anonymous: MmapFlags,
}

impl MmapConsts {
    /// Linux-значения (`<sys/mman.h>`): `MAP_SHARED=0x01`,
    /// `MAP_PRIVATE=0x02`, `MAP_ANONYMOUS=0x20`.
    pub const fn linux() -> Self {
        MmapConsts {
            shared: 0x01,
            private: 0x02,
            anonymous: 0x20,
        }
    }
}

/// integrator: dedup — Linux-`MAP_SHARED` (см. [`MmapConsts::linux`]).
pub const LINUX_MAP_SHARED: MmapFlags = 0x01;
/// integrator: dedup — Linux-`MAP_PRIVATE`.
pub const LINUX_MAP_PRIVATE: MmapFlags = 0x02;
/// integrator: dedup — Linux-`MAP_ANONYMOUS` (он же `MAP_ANON`).
pub const LINUX_MAP_ANONYMOUS: MmapFlags = 0x20;

/// integrator: dedup — Linux `<sys/mman.h>` `PROT_READ`.
pub const PROT_READ: Prot = 0x1;
/// integrator: dedup — Linux `PROT_WRITE`.
pub const PROT_WRITE: Prot = 0x2;
/// integrator: dedup — Linux `PROT_EXEC`.
pub const PROT_EXEC: Prot = 0x4;
/// integrator: dedup — Linux `<fcntl.h>` `O_RDWR` (SysV-ветка `/dev/zero`).
pub const LINUX_O_RDWR: c_int = 0x2;
/// integrator: dedup — Linux glibc/musl `<unistd.h>` `_SC_PAGESIZE`
/// (значение `sysconf`-константы; сверено с системным хидером).
pub const LINUX_SC_PAGESIZE: c_int = 30;

// --- реальный libc FFI (Linux/unix, без крейтов) ---

#[cfg(unix)]
extern "C" {
    #[link_name = "mmap"]
    fn c_mmap(
        addr: MmapPtr,
        len: usize,
        prot: Prot,
        flags: MmapFlags,
        fd: c_int,
        offset: OffT,
    ) -> MmapPtr;
    #[link_name = "munmap"]
    fn c_munmap(addr: MmapPtr, len: usize) -> c_int;
    #[link_name = "mprotect"]
    fn c_mprotect(addr: MmapPtr, len: usize, prot: Prot) -> c_int;
    #[link_name = "open"]
    fn c_open(path: *const std::ffi::c_char, flags: c_int, ...) -> c_int;
    #[link_name = "close"]
    fn c_close(fd: c_int) -> c_int;
    #[link_name = "perror"]
    fn c_perror(msg: *const std::ffi::c_char);
    #[link_name = "sysconf"]
    fn c_sysconf(name: c_int) -> i64; // C: long; Linux x86_64/aarch64 = i64
}

/// Реальный размер страницы: `sysconf(_SC_PAGESIZE)` через libc FFI
/// на Linux/unix; при `<= 0`/ошибке и на не-unix — [`PAGE_SIZE_DEFAULT`]
/// (4096, фолбэк в духе C).
pub fn page_size() -> usize {
    #[cfg(all(unix, target_os = "linux"))]
    {
        let v = unsafe { c_sysconf(LINUX_SC_PAGESIZE) };
        if v > 0 {
            return v as usize;
        }
    }
    PAGE_SIZE_DEFAULT
}

// --- стиль анонимного маппинга (C: #ifdef MAP_ANONYMOUS) ---

/// Какая ветка оригинала доступна на целевой платформе.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnonStyle {
    /// BSD-стиль: есть `MAP_ANONYMOUS`, `fd` передаётся `-1`
    /// (в C это `#ifdef MAP_ANONYMOUS`; `MAP_ANON` фолбэчится в него
    /// макросом в начале файла).
    AnonymousFlag,
    /// SysV-стиль: открывается `/dev/zero`, маппинг — от его дескриптора.
    DevZero,
}

impl AnonStyle {
    /// C: `#ifdef MAP_ANONYMOUS` → `AnonymousFlag`, иначе `DevZero`.
    pub const fn from_has_map_anonymous(has_map_anonymous: bool) -> Self {
        if has_map_anonymous {
            AnonStyle::AnonymousFlag
        } else {
            AnonStyle::DevZero
        }
    }
}

// --- чистая логика flags (реальная, без libc) ---

/// C: `flags = (flags & ~MAP_SHARED) | MAP_PRIVATE` (при обоих
/// определённых; если платформы их не даёт — см. NEEDS в SUMMARY.md,
/// интегратор может передать `shared == private`).
pub fn force_private_flags(flags: MmapFlags, consts: MmapConsts) -> MmapFlags {
    (flags & !consts.shared) | consts.private
}

/// C: `flags | MAP_ANONYMOUS` (только BSD-ветка).
pub fn with_anonymous_flag(flags: MmapFlags, consts: MmapConsts) -> MmapFlags {
    flags | consts.anonymous
}

/// Итоговые `flags` для выбранного стиля: всегда private,
/// в BSD-стиле дополнительно anonymous, в SysV-стиле — без изменений
/// сверх private (флаг anonymous там не существует).
pub fn prepare_flags(flags: MmapFlags, consts: MmapConsts, style: AnonStyle) -> MmapFlags {
    let flags = force_private_flags(flags, consts);
    match style {
        AnonStyle::AnonymousFlag => with_anonymous_flag(flags, consts),
        AnonStyle::DevZero => flags,
    }
}

// --- чистая size/align логика (реальная) ---
// В оригинале эти проверки не выполняются: `len`/`addr`/`offset`
// пробрасываются в `mmap` как есть, и ошибку возвращает ядро.
// Хелперы — для вызывающих/интегратора: обычная страница для mmap
// требует `len > 0`, `addr` либо NULL, либо выровнен на страницу,
// `offset` кратен размеру страницы.

/// `len`, округлённая вверх до кратного `align` (checked).
/// `None` при `align == 0` или переполнении. `len == 0` → `Some(0)`
/// (арифметика; валидность нулевой длины — [`len_is_mappable`]).
pub fn align_up_checked(len: usize, align: usize) -> Option<usize> {
    if align == 0 {
        return None;
    }
    let rem = len % align;
    if rem == 0 {
        Some(len)
    } else {
        len.checked_add(align - rem)
    }
}

/// Выровнено ли значение на `align`. `align == 0` → `false`.
/// `value == 0` (NULL-адрес для `mmap`) считается выровненным.
pub fn is_aligned(value: usize, align: usize) -> bool {
    align != 0 && value % align == 0
}

/// C-контекст: `offset` для `mmap` обязан быть неотрицательным и
/// кратным размеру страницы (иначе ядро вернёт `EINVAL`/`MAP_FAILED`).
pub fn offset_is_page_aligned(offset: OffT, page_size: usize) -> bool {
    page_size != 0 && offset >= 0 && (offset as usize) % page_size == 0
}

/// `mmap` с `len == 0` возвращает `MAP_FAILED`/`EINVAL` — длина обязана
/// быть положительной. В [`mmap_anon_with`] намеренно не проверяется:
/// порт сохраняет семантику C (проброс бэкенду/ядру).
pub fn len_is_mappable(len: usize) -> bool {
    len > 0
}

// --- трейты платформенной обвязки ---

/// Системные вызовы, которые дёргает `mmap_anon`:
/// `mmap` (BSD-стиль), `open("/dev/zero", O_RDWR)`, `mmap` от fd,
/// `close(fd)`, `perror(msg)`. Реализации без дефолтов: реальная —
/// [`LinuxMmapBackend`] (unix), тестовая — мок в `tests`.
pub trait MmapBackend {
    /// C: `mmap(addr, len, prot, flags, -1, offset)` — BSD-стиль,
    /// `flags` уже включает `MAP_PRIVATE | MAP_ANONYMOUS`-нормализацию.
    /// `MAP_FAILED` при ошибке.
    fn map_anonymous(
        &mut self,
        addr: MmapPtr,
        len: usize,
        prot: Prot,
        flags: MmapFlags,
        offset: OffT,
    ) -> MmapPtr;

    /// C: `open("/dev/zero", O_RDWR)` — `fd >= 0` при успехе, `< 0` при ошибке.
    fn open_dev_zero(&mut self) -> c_int;

    /// C: `mmap(addr, len, prot, flags, fd, offset)` — SysV-стиль.
    /// `MAP_FAILED` при ошибке.
    fn map_with_fd(
        &mut self,
        addr: MmapPtr,
        len: usize,
        prot: Prot,
        flags: MmapFlags,
        fd: c_int,
        offset: OffT,
    ) -> MmapPtr;

    /// C: `close(fd)` после SysV-`mmap` (вызывается даже при `MAP_FAILED`).
    fn close(&mut self, fd: c_int);

    /// C: `perror(OPEN_DEV_ZERO_ERROR_PREFIX)` — печать в stderr вместе
    /// с `strerror(errno)`.
    fn perror(&mut self, msg: &str);
}

/// Бэкенд-заглушка для совместимости API: любой вызов паникует —
/// реальную работу делает [`LinuxMmapBackend`].
pub struct StubMmapBackend;

impl MmapBackend for StubMmapBackend {
    fn map_anonymous(
        &mut self,
        _addr: MmapPtr,
        _len: usize,
        _prot: Prot,
        _flags: MmapFlags,
        _offset: OffT,
    ) -> MmapPtr {
        panic!("StubMmapBackend: use LinuxMmapBackend on unix")
    }
    fn open_dev_zero(&mut self) -> c_int {
        panic!("StubMmapBackend: use LinuxMmapBackend on unix")
    }
    fn map_with_fd(
        &mut self,
        _addr: MmapPtr,
        _len: usize,
        _prot: Prot,
        _flags: MmapFlags,
        _fd: c_int,
        _offset: OffT,
    ) -> MmapPtr {
        panic!("StubMmapBackend: use LinuxMmapBackend on unix")
    }
    fn close(&mut self, _fd: c_int) {
        panic!("StubMmapBackend: use LinuxMmapBackend on unix")
    }
    fn perror(&mut self, _msg: &str) {
        panic!("StubMmapBackend: use LinuxMmapBackend on unix")
    }
}

/// Конкретный Linux/unix-бэкенд: настоящие `mmap`/`munmap`/`mprotect`/
/// `open`/`close`/`perror` из libc через `extern "C"` (без крейта `libc`).
/// Stateless; обе ветки C компилируются и реальны на Linux:
/// BSD (`MAP_ANONYMOUS`, `fd=-1`) и SysV (`/dev/zero` + `close`).
/// `flags` приходят уже нормализованными из [`mmap_anon_with`]
/// (force-private, в BSD-стиле с anonymous) — бэкенд сам их не меняет.
#[cfg(unix)]
#[derive(Clone, Copy, Debug, Default)]
pub struct LinuxMmapBackend;

#[cfg(unix)]
impl LinuxMmapBackend {
    /// `page_size()` (sysconf FFI, фолбэк 4096).
    pub fn page_size(&self) -> usize {
        page_size()
    }

    /// C: `munmap(addr, len)` — 0 при успехе, -1 при ошибке.
    ///
    /// # Safety
    /// Как у C: `addr`/`len` — регион, ранее полученный из `mmap*`.
    pub unsafe fn munmap(&self, addr: MmapPtr, len: usize) -> c_int {
        unsafe { c_munmap(addr, len) }
    }

    /// C: `mprotect(addr, len, prot)` — 0 при успехе, -1 при ошибке.
    ///
    /// # Safety
    /// Как у C: `addr` выровнен на страницу, регион принадлежит вызывающему.
    pub unsafe fn mprotect(&self, addr: MmapPtr, len: usize, prot: Prot) -> c_int {
        unsafe { c_mprotect(addr, len, prot) }
    }
}

#[cfg(unix)]
impl MmapBackend for LinuxMmapBackend {
    fn map_anonymous(
        &mut self,
        addr: MmapPtr,
        len: usize,
        prot: Prot,
        flags: MmapFlags,
        offset: OffT,
    ) -> MmapPtr {
        // BSD-стиль: mmap(addr, len, prot, flags|MAP_ANONYMOUS, -1, offset).
        unsafe { c_mmap(addr, len, prot, flags, -1, offset) }
    }

    fn open_dev_zero(&mut self) -> c_int {
        // SysV-стиль: open("/dev/zero", O_RDWR); путь — без аллокаций, из литерала.
        const DEV_ZERO_C: &[u8] = b"/dev/zero\0";
        #[cfg(target_os = "linux")]
        let flags = LINUX_O_RDWR;
        #[cfg(not(target_os = "linux"))]
        let flags = 0x2; // O_RDWR на BSD/macOS тоже 2
        unsafe { c_open(DEV_ZERO_C.as_ptr() as *const std::ffi::c_char, flags) }
    }

    fn map_with_fd(
        &mut self,
        addr: MmapPtr,
        len: usize,
        prot: Prot,
        flags: MmapFlags,
        fd: c_int,
        offset: OffT,
    ) -> MmapPtr {
        // SysV-стиль: mmap(addr, len, prot, flags, fd, offset).
        unsafe { c_mmap(addr, len, prot, flags, fd, offset) }
    }

    fn close(&mut self, fd: c_int) {
        unsafe {
            c_close(fd);
        }
    }

    fn perror(&mut self, msg: &str) {
        use std::ffi::CString;
        let c_msg = CString::new(msg).unwrap_or_else(|_| CString::new("").unwrap());
        unsafe { c_perror(c_msg.as_ptr()) }
    }
}

// --- порт mmap_anon.c: логика (реальная, поверх бэкенда) ---

/// C: `void *mmap_anon(void *addr, size_t len, int prot, int flags, off_t offset)`
/// — вся логика оригинала, параметризованная бэкендом/константами/стилем:
///
/// * `flags` всегда нормализуются в private ([`prepare_flags`]);
/// * BSD-стиль: один вызов `map_anonymous` с `flags | MAP_ANONYMOUS`;
/// * SysV-стиль: `open_dev_zero`; при `fd < 0` — `perror(..)` и возврат
///   `NULL` (не `MAP_FAILED` — как в оригинале); иначе `map_with_fd`,
///   затем безусловный `close(fd)` и возврат результата `mmap`.
///
/// # Safety
/// Контракт как в C: `addr` — либо null, либо указатель на регион,
/// который вызывающий вправе отображать с `prot`; `len`/`offset` —
/// валидные для `mmap` (выравнивание — ответственность вызывающего,
/// см. pure-хелперы выше).
#[allow(clippy::too_many_arguments)]
pub unsafe fn mmap_anon_with<B: MmapBackend>(
    backend: &mut B,
    style: AnonStyle,
    consts: MmapConsts,
    addr: MmapPtr,
    len: usize,
    prot: Prot,
    flags: MmapFlags,
    offset: OffT,
) -> MmapPtr {
    // C: flags = (flags & ~MAP_SHARED) | MAP_PRIVATE; (+ | MAP_ANONYMOUS в BSD)
    let flags = prepare_flags(flags, consts, style);
    match style {
        AnonStyle::AnonymousFlag => {
            // C: mmap(addr, len, prot, flags | MAP_ANONYMOUS, -1, offset)
            backend.map_anonymous(addr, len, prot, flags, offset)
        }
        AnonStyle::DevZero => {
            // C: fd = open("/dev/zero", O_RDWR);
            let fd = backend.open_dev_zero();
            if fd < 0 {
                // C: perror("Cannot open /dev/zero ..."); return NULL;
                backend.perror(OPEN_DEV_ZERO_ERROR_PREFIX);
                return ptr::null_mut();
            }
            // C: result = mmap(addr, len, prot, flags, fd, offset); close(fd);
            let result = backend.map_with_fd(addr, len, prot, flags, fd, offset);
            backend.close(fd);
            result
        }
    }
}

/// C-сигнатура из `mmap_anon.h`: `void *mmap_anon(void *, size_t, int, int, off_t)`.
/// На Linux: [`mmap_anon_with`] с реальным [`LinuxMmapBackend`], Linux-
/// константами и BSD-стилем (`MAP_PRIVATE|MAP_ANONYMOUS`, `fd=-1`) —
/// семантика C: `mmap(NULL, size, PROT_READ|PROT_WRITE, ..., -1, 0)`
/// при типовых аргументах вызывающего. Вне Linux/unix — `MAP_FAILED`.
/// SysV-ветка (`DevZero`) на Linux тоже реальна — через
/// `mmap_anon_with(.., AnonStyle::DevZero, ..)` с тем же бэкендом.
///
/// # Safety
/// Как у [`mmap_anon_with`].
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn mmap_anon(
    addr: MmapPtr,
    len: usize,
    prot: Prot,
    flags: MmapFlags,
    offset: OffT,
) -> MmapPtr {
    #[cfg(all(unix, target_os = "linux"))]
    {
        let mut backend = LinuxMmapBackend;
        unsafe {
            mmap_anon_with(
                &mut backend,
                AnonStyle::AnonymousFlag,
                MmapConsts::linux(),
                addr,
                len,
                prot,
                flags,
                offset,
            )
        }
    }
    #[cfg(not(all(unix, target_os = "linux")))]
    {
        let _ = (addr, len, prot, flags, offset);
        map_failed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAKE: MmapConsts = MmapConsts {
        shared: 0x10,
        private: 0x20,
        anonymous: 0x800,
    };

    const PROT: Prot = 0x3; // PROT_READ | PROT_WRITE (фикстура мока)

    struct MockBackend {
        calls: Vec<String>,
        fd: c_int,
        result: MmapPtr,
    }

    impl MockBackend {
        fn new(fd: c_int, result: MmapPtr) -> Self {
            MockBackend {
                calls: Vec::new(),
                fd,
                result,
            }
        }
    }

    impl MmapBackend for MockBackend {
        fn map_anonymous(
            &mut self,
            addr: MmapPtr,
            len: usize,
            prot: Prot,
            flags: MmapFlags,
            offset: OffT,
        ) -> MmapPtr {
            self.calls.push(format!(
                "map_anon:addr={:p}:len={len}:prot={prot}:flags={flags:#x}:off={offset}",
                addr as *const _
            ));
            self.result
        }
        fn open_dev_zero(&mut self) -> c_int {
            self.calls.push("open:/dev/zero".to_string());
            self.fd
        }
        fn map_with_fd(
            &mut self,
            addr: MmapPtr,
            len: usize,
            prot: Prot,
            flags: MmapFlags,
            fd: c_int,
            offset: OffT,
        ) -> MmapPtr {
            self.calls.push(format!(
                "map_fd:addr={:p}:len={len}:prot={prot}:flags={flags:#x}:fd={fd}:off={offset}",
                addr as *const _
            ));
            self.result
        }
        fn close(&mut self, fd: c_int) {
            self.calls.push(format!("close:{fd}"));
        }
        fn perror(&mut self, msg: &str) {
            self.calls.push(format!("perror:{msg}"));
        }
    }

    fn ptr_at(v: usize) -> MmapPtr {
        v as MmapPtr
    }

    #[test]
    fn force_private_clears_shared_keeps_rest() {
        // shared|прочий бит -> private|прочий бит, shared снят.
        assert_eq!(force_private_flags(0x10 | 0x01, FAKE), 0x20 | 0x01);
        assert_eq!(force_private_flags(0x01, FAKE), 0x20 | 0x01);
        // private на месте не дублируется.
        assert_eq!(force_private_flags(0x20, FAKE), 0x20);
        // Linux-константы: MAP_SHARED(0x01) -> MAP_PRIVATE(0x02).
        assert_eq!(
            force_private_flags(0x01 | 0x08, MmapConsts::linux()),
            0x02 | 0x08
        );
    }

    #[test]
    fn prepare_flags_adds_anonymous_only_in_bsd_style() {
        assert_eq!(
            prepare_flags(0x10 | 0x01, FAKE, AnonStyle::AnonymousFlag),
            0x20 | 0x800 | 0x01
        );
        assert_eq!(
            prepare_flags(0x10 | 0x01, FAKE, AnonStyle::DevZero),
            0x20 | 0x01
        );
        assert_eq!(with_anonymous_flag(0x01, FAKE), 0x800 | 0x01);
    }

    #[test]
    fn style_from_has_map_anonymous() {
        assert_eq!(
            AnonStyle::from_has_map_anonymous(true),
            AnonStyle::AnonymousFlag
        );
        assert_eq!(
            AnonStyle::from_has_map_anonymous(false),
            AnonStyle::DevZero
        );
    }

    #[test]
    fn linux_consts_match_sys_mman() {
        let c = MmapConsts::linux();
        assert_eq!((c.shared, c.private, c.anonymous), (0x01, 0x02, 0x20));
        assert_eq!(LINUX_MAP_SHARED, 0x01);
        assert_eq!(LINUX_MAP_PRIVATE, 0x02);
        assert_eq!(LINUX_MAP_ANONYMOUS, 0x20);
    }

    #[test]
    fn anonymous_branch_maps_once_with_normalized_flags() {
        let mut b = MockBackend::new(-1, ptr_at(0x1000));
        let r = unsafe {
            mmap_anon_with(
                &mut b,
                AnonStyle::AnonymousFlag,
                FAKE,
                ptr::null_mut(),
                8192,
                PROT,
                0x10 | 0x01, // MAP_SHARED + флаг 0x01
                4096,
            )
        };
        assert_eq!(r, ptr_at(0x1000));
        assert_eq!(
            b.calls,
            vec![
                "map_anon:addr=0x0:len=8192:prot=3:flags=0x821:off=4096".to_string()
            ]
        );
    }

    #[test]
    fn devzero_branch_open_map_close_in_order() {
        let mut b = MockBackend::new(7, ptr_at(0x2000));
        let r = unsafe {
            mmap_anon_with(
                &mut b,
                AnonStyle::DevZero,
                FAKE,
                ptr_at(0x3000),
                4096,
                PROT,
                0x10, // только MAP_SHARED
                0,
            )
        };
        assert_eq!(r, ptr_at(0x2000));
        // flags: shared снят, private выставлен, anonymous НЕ добавлен.
        assert_eq!(
            b.calls,
            vec![
                "open:/dev/zero".to_string(),
                "map_fd:addr=0x3000:len=4096:prot=3:flags=0x20:fd=7:off=0".to_string(),
                "close:7".to_string(),
            ]
        );
    }

    #[test]
    fn devzero_open_failure_perror_and_null_no_map_no_close() {
        let mut b = MockBackend::new(-1, ptr_at(0x2000));
        let r = unsafe {
            mmap_anon_with(
                &mut b,
                AnonStyle::DevZero,
                FAKE,
                ptr::null_mut(),
                4096,
                PROT,
                0,
                0,
            )
        };
        // C: return NULL (не MAP_FAILED).
        assert!(r.is_null());
        assert!(!is_map_failed(r));
        assert_eq!(b.calls.len(), 2);
        assert_eq!(b.calls[0], "open:/dev/zero");
        assert_eq!(
            b.calls[1],
            "perror:Cannot open /dev/zero for READ+WRITE. Check permissions! error: "
        );
    }

    #[test]
    fn devzero_map_failure_still_closes_fd() {
        let mut b = MockBackend::new(9, map_failed());
        let r = unsafe {
            mmap_anon_with(
                &mut b,
                AnonStyle::DevZero,
                FAKE,
                ptr::null_mut(),
                4096,
                PROT,
                0,
                0,
            )
        };
        assert!(is_map_failed(r));
        assert_eq!(b.calls.len(), 3);
        assert_eq!(b.calls[2], "close:9");
    }

    #[test]
    fn map_failed_sentinel_is_minus_one_not_null() {
        assert_eq!(map_failed() as usize, usize::MAX);
        assert!(is_map_failed(map_failed()));
        assert!(!is_map_failed(ptr::null_mut()));
        assert!(!is_map_failed(ptr_at(0x1000)));
    }

    #[test]
    fn align_up_checked_math_and_overflow() {
        assert_eq!(align_up_checked(0, 4096), Some(0));
        assert_eq!(align_up_checked(1, 4096), Some(4096));
        assert_eq!(align_up_checked(4096, 4096), Some(4096));
        assert_eq!(align_up_checked(4097, 4096), Some(8192));
        assert_eq!(align_up_checked(10, 3), Some(12));
        assert_eq!(align_up_checked(10, 0), None);
        assert_eq!(align_up_checked(usize::MAX, 4096), None);
        assert_eq!(
            align_up_checked(PAGE_SIZE_DEFAULT, PAGE_SIZE_DEFAULT),
            Some(4096)
        );
    }

    #[test]
    fn alignment_predicates() {
        assert!(is_aligned(0, 4096));
        assert!(is_aligned(8192, 4096));
        assert!(!is_aligned(8191, 4096));
        assert!(!is_aligned(8192, 0));
        assert!(offset_is_page_aligned(0, 4096));
        assert!(offset_is_page_aligned(8192, 4096));
        assert!(!offset_is_page_aligned(4097, 4096));
        assert!(!offset_is_page_aligned(-4096, 4096));
        assert!(!offset_is_page_aligned(4096, 0));
    }

    #[test]
    fn len_zero_is_not_mappable_but_aligns_to_zero() {
        assert!(!len_is_mappable(0));
        assert!(len_is_mappable(1));
        assert_eq!(align_up_checked(0, PAGE_SIZE_DEFAULT), Some(0));
    }

    /// Реальный smoke: настоящий `mmap`/`mprotect`/`munmap` через libc FFI
    /// (Linux/unix). MAP_SHARED на входе — `mmap_anon` обязан force-private.
    #[cfg(unix)]
    #[test]
    fn real_mmap_mprotect_munmap_smoke() {
        let backend = LinuxMmapBackend;
        let len = backend.page_size();
        assert!(len > 0 && len.is_power_of_two());
        let ptr = unsafe {
            mmap_anon(
                ptr::null_mut(),
                len,
                PROT_READ | PROT_WRITE,
                LINUX_MAP_SHARED, // нормализуется в MAP_PRIVATE внутри
                0,
            )
        };
        assert!(!ptr.is_null(), "mmap_anon вернул NULL");
        assert!(!is_map_failed(ptr), "mmap_anon вернул MAP_FAILED");
        // Запись разрешена, анонимная память обнулена ядром.
        unsafe {
            *(ptr as *mut u8) = 0xAB;
            *(ptr as *mut u8).add(len - 1) = 0xCD;
        }
        assert_eq!(unsafe { *(ptr as *const u8) }, 0xAB);
        assert_eq!(unsafe { *(ptr as *const u8).add(1) }, 0);
        // mprotect в read-only, затем munmap — оба rc 0.
        let rc_prot = unsafe { backend.mprotect(ptr, len, PROT_READ) };
        let rc_unmap = unsafe { backend.munmap(ptr, len) };
        assert_eq!(rc_prot, 0, "mprotect failed");
        assert_eq!(rc_unmap, 0, "munmap failed");
    }
}
