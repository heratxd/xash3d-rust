//! Порт `engine/common/crashhandler.c` (403 строки, Mittorn, GPLv3) — PASS 1.
//!
//! В оригинале три взаимно исключающие ветки `#if XASH_CRASHHANDLER`:
//!
//! 1. `CRASHHANDLER_DBGHELP / CRASHHANDLER_WIN32` (Windows): `ModuleName`,
//!    `stack_trace` (DbgHelp `StackWalk64`, макс. 25 кадров, буфер 1024),
//!    `Sys_Crash(PEXCEPTION_POINTERS)` как top-level exception filter,
//!    `Sys_SetupCrashHandler` (`SetErrorMode(SEM_FAILCRITICALERRORS)` +
//!    `SetUnhandledExceptionFilter`) / `Sys_RestoreCrashHandler`.
//! 2. `CRASHHANDLER_UCONTEXT` (POSIX): `printframe` (`dladdr`),
//!    `Sys_Crash(int, siginfo_t*, void* context)` — signal handler с
//!    `SA_SIGINFO | SA_ONSTACK` на SIGSEGV/SIGABRT/SIGBUS/SIGILL,
//!    восстановление pc/bp/sp из `ucontext_t` по архитектуре/ОС,
//!    обход цепочки frame-pointer (макс. 128 кадров), дамп 32 слов стека,
//!    запись заголовка сразу в fd 2 и log-fd до разбора стека
//!    («Safe actions first, stack and memory may be corrupted»),
//!    `mprotect` страниц bp/sp страницами (`(int)ptr` — 32-битное усечение!),
//!    затем `Msg`/`MSGBOX`, `CL_Crashed`, `Sys_Quit`. Установка/восстановление
//!    через единственный глобальный `struct sigaction oldFilter`.
//! 3. `CRASHHANDLER_NULL`: пустые `Sys_SetupCrashHandler` /
//!    `Sys_RestoreCrashHandler`.
//!
//! Архитектуры POSIX-ветки (реестры pc/bp/sp в ucontext):
//!
//! | arch | glibc | FreeBSD | NetBSD | OpenBSD |
//! |------|-------|---------|--------|---------|
//! | x86_64 | `gregs[REG_RIP/RBP/RSP]` | `mc_rip/mc_rbp/mc_rsp` | `__gregs[REG_RIP/RBP/RSP]` | `sc_rip/sc_rbp/sc_rsp` |
//! | i386 | `gregs[REG_EIP/EBP/ESP]` | `mc_eip/mc_ebp/mc_esp` | `__gregs[REG_EIP/EBP/ESP]` | `sc_eip/sc_ebp/sc_rsp`→`sc_esp` |
//! | aarch64 | `uc_mcontext.pc`, `regs[29]`, `sp` (arm not tested) | | | |
//! | arm | `uc_mcontext.arm_pc/arm_fp/arm_sp` | | | |
//!
//! Что здесь REAL: всё форматирование (`printframe`, `ModuleName`,
//! Windows-стектрейс, заголовки), чистая логика решений
//! (рекурсия-гард, developer<=0 → quit, host NORMAL → CL_Crashed и т.п.),
//! обход цепочки BP с инжектируемыми «чтение памяти»/«mprotect»-проверками,
//! последовательное восстановление-per-signal через trait-ы, а с
//! REALIZATION-прохода на Linux — боевые FFI-вызовы libc без зависимостей:
//! `sigaction` (регистрация/восстановление, layout сверен с glibc x86_64:
//! буфер 152 байта, handler@0, mask@8, flags@136), `dladdr`
//! (`DlAddrResolver`), `backtrace`/`backtrace_symbols`, `strsignal`,
//! `mprotect`/`write`/`fflush`/`raise`/`_exit` в обработчике, извлечение
//! pc/bp/sp из glibc `ucontext_t` (x86_64: gregs@ucontext+40,
//! REG_RIP=16/REG_RBP=10/REG_RSP=15; aarch64: regs[29]/sp/pc).
//! Windows-ветки (DbgHelp/Win32) — cfg-gated `Err`/no-op: регистрация
//! фильтра возвращает ошибку, `run_windows_sys_crash` печатает warn-строку
//! и возвращает `EXCEPTION_CONTINUE_EXECUTION`. Типы, помеченные `dedup:`, —
//! кандидаты на слияние в центральные общие типы при дедупликации батчей.
#![allow(dead_code)]

#[allow(unused_imports)]
use std::os::raw::{c_char, c_int, c_long, c_ulong, c_void};

// dedup: HostKind заменяет enum host.type движка (HOST_NORMAL/HOST_DEDICATED/...);
// в crashhandler.c сравнивается только с HOST_NORMAL и HOST_CRASHED.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostKind {
    Normal,
    Dedicated,
    Other,
}

/// Лимит сообщения Windows-ветки: `char message[1024]`.
pub const WINDOWS_MESSAGE_CAP: usize = 1024;
/// Лимит сообщения POSIX-ветки: `char message[4096]`.
pub const POSIX_MESSAGE_CAP: usize = 4096;
/// Windows `stack_trace`: цикл `for (i = 0; i < 25; i++)`.
pub const WINDOWS_MAX_FRAMES: usize = 25;
/// POSIX: условие продолжения `while (bp && i < 128)`.
pub const POSIX_MAX_BACKTRACE: usize = 128;
/// POSIX дамп стека: `for (i = 0; i < 32; i++) printframe(..., sp[i])`.
pub const POSIX_STACK_DUMP_WORDS: usize = 32;

/// `EXCEPTION_CONTINUE_EXECUTION` (Windows, `(LONG)0xFFFFFFFF`).
pub const EXCEPTION_CONTINUE_EXECUTION: i32 = -1;
/// `EXCEPTION_CONTINUE_SEARCH` (Windows) — в оригинале не возвращается.
pub const EXCEPTION_CONTINUE_SEARCH: i32 = 0;

// ===========================================================================
// FFI к libc (Linux/Unix, без крейта libc: extern "C" напрямую)
// ===========================================================================
// Layout glibc `struct sigaction` (Linux x86_64/aarch64, сверено с
// /usr/include/bits/sigaction.h и offsetof-программой на хосте):
// handler@0 (8), sa_mask sigset_t@8 (128 байт), sa_flags int@136 (usize-слово),
// sa_restorer@144; sizeof = 152 = 19 u64-слов. Маска в SavedSigaction хранится
// обрезанной до первых 64 бит (mask_lo) — как спроектировано в PASS 1.

#[cfg(unix)]
#[repr(C)]
struct DlInfoFfi {
    dli_fname: *const c_char,
    dli_fbase: *mut c_void,
    dli_sname: *const c_char,
    dli_saddr: *mut c_void,
}

#[cfg(unix)]
extern "C" {
    fn sigaction(signum: c_int, act: *const c_void, oldact: *mut c_void) -> c_int;
    fn mprotect(addr: *mut c_void, len: usize, prot: c_int) -> c_int;
    fn write(fd: c_int, buf: *const c_void, count: usize) -> isize;
    fn fflush(stream: *mut c_void) -> c_int;
    fn raise(sig: c_int) -> c_int;
    fn _exit(status: c_int) -> !;
    fn sysconf(name: c_int) -> c_long;
    fn backtrace(buffer: *mut *mut c_void, size: c_int) -> c_int;
    fn backtrace_symbols(buffer: *const *mut c_void, size: c_int) -> *mut *mut c_char;
    fn free(ptr: *mut c_void);
    fn dladdr(addr: *const c_void, info: *mut DlInfoFfi) -> c_int;
    fn strsignal(sig: c_int) -> *const c_char;
}

/// Платформы с реальным `sigaction`: Linux x86_64/aarch64 (layout выше).
#[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
const SIGACTION_SUPPORTED: bool = true;
#[cfg(not(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64"))))]
const SIGACTION_SUPPORTED: bool = false;

/// OS-бит `SA_SIGINFO` (Linux generic: 0x4).
#[cfg(unix)]
const SA_SIGINFO_OS: usize = 0x4;
/// OS-бит `SA_ONSTACK` (Linux generic: 0x0800_0000).
#[cfg(unix)]
const SA_ONSTACK_OS: usize = 0x0800_0000;
/// `_SC_PAGESIZE` (glibc Linux: 30).
#[cfg(unix)]
const SC_PAGESIZE: c_int = 30;
/// Число u64-слов в glibc `struct sigaction` (152/8).
#[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
const SIGACTION_WORDS: usize = 19;

/// Форматирование C `%p` (glibc): адрес — `0x…`, NULL — `(nil)`.
pub fn format_c_ptr(addr: usize) -> String {
    if addr == 0 {
        "(nil)".to_string()
    } else {
        format!("{addr:#x}")
    }
}

/// Ограниченный буфер в стиле `Q_snprintf(buf+len, cap-len, …)`:
/// строки урезаются по границе `cap` байт (по границам char в Rust).
/// Возвращаемое из `push_str_truncated` — фактически записанное число байт;
/// C `len += Q_snprintf(...)` добавлял бы would-be длину даже при обрезке
/// (переполнение `len` — баг оригинала, здесь сознательно не повторяем).
#[derive(Clone, Debug)]
pub struct BoundedBuffer {
    cap: usize,
    buf: String,
}

impl BoundedBuffer {
    pub fn new(cap: usize) -> Self {
        BoundedBuffer {
            cap,
            buf: String::new(),
        }
    }
    pub fn len(&self) -> usize {
        self.buf.len()
    }
    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }
    pub fn remaining(&self) -> usize {
        self.cap.saturating_sub(self.buf.len())
    }
    pub fn as_str(&self) -> &str {
        &self.buf
    }
    /// Дописывает кусок с обрезкой по `cap`; возвращает записанные байты.
    pub fn push_str_truncated(&mut self, piece: &str) -> usize {
        let mut room = self.remaining();
        let start = self.buf.len();
        for ch in piece.chars() {
            if ch.len_utf8() > room {
                break;
            }
            self.buf.push(ch);
            room -= ch.len_utf8();
        }
        self.buf.len() - start
    }
}

// ===========================================================================
// Общая чистая логика ModuleName (Windows-ветка)
// ===========================================================================

/// dedup: минимальная снимок-модель `MODULEINFO` + имя модуля из
/// `EnumProcessModules`/`GetModuleInformation`/`GetModuleBaseName`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleInfo {
    pub base: usize,
    pub size: usize,
    pub name: String,
}

/// Поиск модуля по адресу с точным условием оригинала:
/// `(address > lpBaseOfDll) && (address < lpBaseOfDll + SizeOfImage)`.
/// Нижняя граница строгая: адрес, равный базе, модуль НЕ находит.
pub fn find_module<'a>(modules: &'a [ModuleInfo], address: usize) -> Option<&'a ModuleInfo> {
    modules
        .iter()
        .find(|m| address > m.base && address < m.base.wrapping_add(m.size))
}

/// `ModuleName(process, name, address, len)` — чистая часть:
/// `len < 3` → возвращает 0 и ничего не пишет (пустая строка);
/// нашёлся модуль → `GetModuleBaseName`; иначе `Q_snprintf(name, len, "???")`.
pub fn module_name_for(modules: &[ModuleInfo], address: usize, buf_len: usize) -> String {
    if buf_len < 3 {
        return String::new();
    }
    match find_module(modules, address) {
        Some(m) => m.name.clone(),
        None => "???".to_string(),
    }
}

/// Длина, которую вернул бы `ModuleName` (для `len += …` в оригинале;
/// при `buf_len < 3` оригинал возвращает 0).
pub fn module_name_written_len(modules: &[ModuleInfo], address: usize, buf_len: usize) -> usize {
    module_name_for(modules, address, buf_len).len()
}

// ===========================================================================
// Windows-ветка: форматирование stack_trace
// ===========================================================================

/// dedup: результат `IMAGEHLP_LINE64` + displacement из `SymGetLineFromAddr64`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineInfo {
    pub file: String,
    pub line_number: u32,
    pub displacement: u32,
}

/// Один кадр Windows-стектрейса: `AddrPC.Offset`, имя из `SymFromAddr`,
/// строка из `SymGetLineFromAddr64` (если разрешилась).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WinFrame {
    pub pc: usize,
    pub symbol: Option<String>,
    pub line: Option<LineInfo>,
}

/// `"%s:%d:%d"` для строк `Exception:`/`PC:`/`Frame:`/`(%s:%d:%d) `.
pub fn format_line_info(line: &LineInfo) -> String {
    format!("{}:{}:{}", line.file, line.line_number, line.displacement)
}

/// Начало кадра C: `Q_snprintf(..., "% 2d %p", i, AddrPC.Offset)`.
pub fn format_windows_frame_header(index: usize, pc: usize) -> String {
    format!("{:2} {}", index, format_c_ptr(pc))
}

/// Альтернативная (без DbgHelp) ветка `Sys_Crash`:
/// `Sys_Warn("Sys_Crash: call %p at address %p", ExceptionAddress, ExceptionCode)`
/// — аргументы в оригинале стоят именно в таком (перепутанном) порядке,
/// воспроизводим как есть. Без trailing `\n` (его добавляет `Sys_Warn`).
pub fn format_windows_warn(exception_address: usize, exception_code: u32) -> String {
    format!(
        "Sys_Crash: call {} at address {}",
        format_c_ptr(exception_address),
        format_c_ptr(exception_code as usize)
    )
}

/// Чистое форматирование `stack_trace(PEXCEPTION_POINTERS)`:
/// заголовок `Sys_Crash: address %p, code %p\n`, опциональные строки
/// `Exception:`/`PC:`/`Frame:` (только если `SymGetLineFromAddr64` успешна),
/// затем до [`WINDOWS_MAX_FRAMES`] кадров вида
/// `"% 2d %p" [" %s "] ["(%s:%d:%d) "] "(" ModuleName ")\n"`,
/// всё с обрезкой по [`WINDOWS_MESSAGE_CAP`]. SDL `MessageBox` и
/// `Sys_PrintLog` — эффекты вне чистой функции (см. stub-обработчик).
pub fn format_windows_stack_trace(
    exception_address: usize,
    exception_code: u32,
    exception_line: Option<&LineInfo>,
    pc_line: Option<&LineInfo>,
    frame_line: Option<&LineInfo>,
    frames: &[WinFrame],
    modules: &[ModuleInfo],
) -> String {
    let mut out = BoundedBuffer::new(WINDOWS_MESSAGE_CAP);
    out.push_str_truncated(&format!(
        "Sys_Crash: address {}, code {}\n",
        format_c_ptr(exception_address),
        format_c_ptr(exception_code as usize)
    ));
    for (prefix, line) in [
        ("Exception", exception_line),
        ("PC", pc_line),
        ("Frame", frame_line),
    ] {
        if let Some(line) = line {
            out.push_str_truncated(&format!("{}: {}\n", prefix, format_line_info(line)));
        }
    }
    for (i, frame) in frames.iter().take(WINDOWS_MAX_FRAMES).enumerate() {
        out.push_str_truncated(&format_windows_frame_header(i, frame.pc));
        if let Some(symbol) = &frame.symbol {
            out.push_str_truncated(&format!(" {} ", symbol));
        }
        if let Some(line) = &frame.line {
            out.push_str_truncated(&format!("({}) ", format_line_info(line)));
        }
        out.push_str_truncated("(");
        // ModuleName вызывается с оставшейся длиной буфера: < 3 → пишет 0 байт.
        let piece = module_name_for(modules, frame.pc, out.remaining());
        out.push_str_truncated(&piece);
        out.push_str_truncated(")\n");
    }
    out.buf
}

// ===========================================================================
// Windows-ветка: логика решений Sys_Crash / Setup / Restore
// ===========================================================================

/// Итог Windows `Sys_Crash`: вернуть `EXCEPTION_CONTINUE_EXECUTION`,
/// делегировать старому фильтру (`oldFilter(pInfo)`) или выйти сразу
/// после `Sys_Quit()` (оригинал в developer<=0-ветке возвращает
/// `EXCEPTION_CONTINUE_EXECUTION`, минуя старый фильтр).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowsCrashResult {
    ContinueExecution,
    DelegateToOldFilter,
    QuitContinueExecution,
}

impl WindowsCrashResult {
    /// Код возврата фильтра: делегирование возвращает результат старого
    /// фильтра; обе continue-ветки — [`EXCEPTION_CONTINUE_EXECUTION`].
    pub fn code(self, old_filter_result: Option<i32>) -> i32 {
        match self {
            WindowsCrashResult::DelegateToOldFilter => {
                old_filter_result.unwrap_or(EXCEPTION_CONTINUE_EXECUTION)
            }
            _ => EXCEPTION_CONTINUE_EXECUTION,
        }
    }
}

/// План Windows-`Sys_Crash` — чистая копия ветвлений оригинала.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowsCrashPlan {
    /// `host.crashed = true` (только при `host.state != HOST_CRASHED`).
    pub set_crashed_flag: bool,
    /// DbgHelp-ветка вызвала бы `stack_trace`.
    pub traced: bool,
    /// Не-DbgHelp-ветка вызвала бы `Sys_Warn` (см. [`format_windows_warn`]).
    pub warned: bool,
    /// `host.type == HOST_NORMAL` → `CL_Crashed()`.
    pub client_notified: bool,
    /// Иначе (`host.type != HOST_NORMAL`) → `host.state = HOST_CRASHED`.
    pub set_state_crashed: bool,
    /// `host.developer <= 0` → `Sys_Quit()` и немедленный возврат.
    pub quit: bool,
    /// Все остальные состояния → `Sys_DestroyConsole()`.
    pub destroy_console: bool,
    pub result: WindowsCrashResult,
}

/// Чистая логика Windows `Sys_Crash(PEXCEPTION_POINTERS)`:
/// рекурсия-гард `host.state != HOST_CRASHED`; внутри — trace/warn,
/// `CL_Crashed` или установка состояния, `developer <= 0` → quit+continue
/// без старого фильтра, иначе `Sys_DestroyConsole`; снаружи —
/// `oldFilter ? oldFilter(pInfo) : EXCEPTION_CONTINUE_EXECUTION`.
pub fn plan_windows_crash(
    already_crashed: bool,
    host_kind: HostKind,
    developer: i32,
    has_old_filter: bool,
    use_dbghelp: bool,
) -> WindowsCrashPlan {
    if already_crashed {
        return WindowsCrashPlan {
            set_crashed_flag: false,
            traced: false,
            warned: false,
            client_notified: false,
            set_state_crashed: false,
            quit: false,
            destroy_console: false,
            result: if has_old_filter {
                WindowsCrashResult::DelegateToOldFilter
            } else {
                WindowsCrashResult::ContinueExecution
            },
        };
    }
    let normal = host_kind == HostKind::Normal;
    let (quit, destroy_console, result) = if developer <= 0 {
        (true, false, WindowsCrashResult::QuitContinueExecution)
    } else if has_old_filter {
        (false, true, WindowsCrashResult::DelegateToOldFilter)
    } else {
        (false, true, WindowsCrashResult::ContinueExecution)
    };
    WindowsCrashPlan {
        set_crashed_flag: true,
        traced: use_dbghelp,
        warned: !use_dbghelp,
        client_notified: normal,
        set_state_crashed: !normal,
        quit,
        destroy_console,
        result,
    }
}

// ===========================================================================
// POSIX-ветка: printframe, заголовок, обход цепочки BP
// ===========================================================================

/// dedup: снимок `Dl_info` из `dladdr` для `printframe`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DlInfo {
    /// `dli_sname` (None → печать только модуля).
    pub symbol: Option<String>,
    /// `dli_saddr` — адрес начала символа (для `addr - saddr`).
    pub symbol_addr: usize,
    /// `dli_fname` — файл/путь модуля.
    pub module: String,
}

/// Разрешение адреса в символ/модуль — замена `dladdr` (нужен libc).
/// Реализацию для продакшн-сборки даёт неполный stub ниже; чистая
/// логика форматирования работает с любым резолвером (в тестах — стабы).
pub trait SymbolResolver {
    fn lookup(&self, addr: usize) -> Option<DlInfo>;
}

/// Боевой резолвер поверх libc `dladdr(3)` (Unix): символ + модуль по адресу.
/// На не-Unix всегда `None` (форматирование деградирует до голого адреса).
pub struct DlAddrResolver;

impl SymbolResolver for DlAddrResolver {
    fn lookup(&self, addr: usize) -> Option<DlInfo> {
        #[cfg(unix)]
        {
            if addr == 0 {
                return None;
            }
            let mut info = DlInfoFfi {
                dli_fname: std::ptr::null(),
                dli_fbase: std::ptr::null_mut(),
                dli_sname: std::ptr::null(),
                dli_saddr: std::ptr::null_mut(),
            };
            let rc = unsafe { dladdr(addr as *const c_void, &mut info) };
            if rc == 0 {
                return None;
            }
            let cstr = |p: *const c_char| -> Option<String> {
                if p.is_null() {
                    None
                } else {
                    Some(
                        unsafe { std::ffi::CStr::from_ptr(p) }
                            .to_string_lossy()
                            .into_owned(),
                    )
                }
            };
            return Some(DlInfo {
                symbol: cstr(info.dli_sname),
                symbol_addr: info.dli_saddr as usize,
                module: cstr(info.dli_fname).unwrap_or_default(),
            });
        }
        #[allow(unreachable_code)]
        {
            let _ = addr;
            None
        }
    }
}

/// Сырой backtrace адресов через libc `backtrace(3)` (Unix). На не-Unix — пусто.
/// `#[inline(never)]` нужен, чтобы первый кадр был реальным вызовом.
#[inline(never)]
pub fn raw_backtrace(max_frames: usize) -> Vec<usize> {
    #[cfg(unix)]
    {
        if max_frames == 0 {
            return Vec::new();
        }
        let cap = max_frames.min(i32::MAX as usize);
        let mut buf = vec![std::ptr::null_mut::<c_void>(); cap];
        let n = unsafe { backtrace(buf.as_mut_ptr(), cap as c_int) };
        if n <= 0 {
            return Vec::new();
        }
        return buf[..(n as usize).min(cap)]
            .iter()
            .map(|p| *p as usize)
            .collect();
    }
    #[allow(unreachable_code)]
    {
        let _ = max_frames;
        Vec::new()
    }
}

/// Символьные строки через `backtrace_symbols(3)`: массив строк malloc'ится
/// libc и освобождается здесь `free()` (сами строки по man освобождать нельзя).
#[inline(never)]
pub fn backtrace_symbol_strings(max_frames: usize) -> Vec<String> {
    #[cfg(unix)]
    {
        let addrs = raw_backtrace(max_frames);
        if addrs.is_empty() {
            return Vec::new();
        }
        let ptrs: Vec<*mut c_void> = addrs.iter().map(|&a| a as *mut c_void).collect();
        let arr = unsafe { backtrace_symbols(ptrs.as_ptr(), ptrs.len() as c_int) };
        if arr.is_null() {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(ptrs.len());
        for i in 0..ptrs.len() {
            let p = unsafe { *arr.add(i) };
            if p.is_null() {
                out.push(String::new());
            } else {
                out.push(
                    unsafe { std::ffi::CStr::from_ptr(p) }
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
        unsafe { free(arr as *mut c_void) };
        return out;
    }
    #[allow(unreachable_code)]
    {
        let _ = max_frames;
        Vec::new()
    }
}

/// Человекочитаемое описание сигнала через libc `strsignal(3)` (Unix,
/// локализованное glibc: напр. 11 → "Segmentation fault"); fallback — таблица.
pub fn signal_description(signal: i32) -> String {
    #[cfg(unix)]
    {
        let p = unsafe { strsignal(signal) };
        if !p.is_null() {
            return unsafe { std::ffi::CStr::from_ptr(p) }
                .to_string_lossy()
                .into_owned();
        }
    }
    match signal {
        4 => "SIGILL".to_string(),
        6 => "SIGABRT".to_string(),
        7 => "SIGBUS".to_string(),
        11 => "SIGSEGV".to_string(),
        _ => format!("signal {signal}"),
    }
}

/// `printframe(buf, len, i, addr)` — точное форматирование:
/// `len <= 0` → 0 (в Rust — пустая строка);
/// есть символ: `"% 2d: %p <%s+%lu> (%s)\n"` (i, addr, sname, addr-saddr, fname);
/// только модуль: `"% 2d: %p (%s)\n"`; ничего: `"% 2d: %p\n"`.
/// Смещение — беззнаковое вычитание оригинала (`unsigned long`).
pub fn format_frame(index: usize, addr: usize, info: Option<&DlInfo>) -> String {
    match info {
        Some(info) => match &info.symbol {
            Some(symbol) => format!(
                "{:2}: {} <{}+{}> ({})\n",
                index,
                format_c_ptr(addr),
                symbol,
                addr.wrapping_sub(info.symbol_addr),
                info.module
            ),
            None => format!(
                "{:2}: {} ({})\n",
                index,
                format_c_ptr(addr),
                info.module
            ),
        },
        None => format!("{:2}: {}\n", index, format_c_ptr(addr)),
    }
}

/// dedup: снимок `siginfo_t` для заголовка POSIX-обработчика.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SigInfo {
    pub signal: i32,
    pub err_no: i32,
    pub code: i32,
    pub addr: usize,
    /// `si_ptr` (на FreeBSD/NetBSD/OpenBSD в сообщение не печатается).
    pub ptr: usize,
}

/// Заголовок POSIX `Sys_Crash`: BSD-ветка —
/// `"Sys_Crash: signal %d, err %d with code %d at %p\n"`, остальные —
/// с дополнительным ` %p` (si_ptr).
pub fn format_crash_header_posix(info: &SigInfo, bsd_style: bool) -> String {
    if bsd_style {
        format!(
            "Sys_Crash: signal {}, err {} with code {} at {}\n",
            info.signal,
            info.err_no,
            info.code,
            format_c_ptr(info.addr)
        )
    } else {
        format!(
            "Sys_Crash: signal {}, err {} with code {} at {} {}\n",
            info.signal,
            info.err_no,
            info.code,
            format_c_ptr(info.addr),
            format_c_ptr(info.ptr)
        )
    }
}

/// Выравнивание страницы из оригинала:
/// `(char *)(((int)bp + (pagesize-1)) & ~(pagesize-1))`.
/// Внимание: каст `(int)` усекает указатель до 32 бит — воспроизводим
/// (на 64-битных системах это баг оригинала, но поведение то же).
/// При `pagesize == 0` возвращает адрес как есть (sysconf такого не даёт).
pub fn page_align_up(addr: usize, pagesize: usize) -> usize {
    if pagesize == 0 {
        return addr;
    }
    let a = addr as u32;
    let p = pagesize as u32;
    (a.wrapping_add(p - 1) & !(p - 1)) as usize
}

/// Сбор адресов backtrace по цепочке frame-pointer — чистая часть цикла
/// оригинала (`do { printframe(++i, pc); mprotect(bp)-попытки; mprotect(bp[0]);
/// pc = bp[1]; bp = bp[0]; } while (bp && i < 128)`):
/// - `read_bp(bp_addr)` возвращает `(bp[0], bp[1])` = (предыдущий bp, return pc);
/// - `can_protect(addr)` — удался ли хоть один из четырёх `mprotect`
///   вариантов оригинала для страницы адреса; провал по bp или по bp[0] → break;
/// - `bp == None` на входе: один кадр печатается, дальше break
///   (оригинал в этом месте разыменовывал бы NULL — здесь безопасный стоп);
/// - след. bp == 0 → стоп по условию `while(bp && …)`.
pub fn collect_backtrace<F, P>(
    mut pc: usize,
    mut bp: Option<usize>,
    mut read_bp: F,
    mut can_protect: P,
) -> Vec<usize>
where
    F: FnMut(usize) -> (usize, usize),
    P: FnMut(usize) -> bool,
{
    let mut out = Vec::new();
    let mut i = 0usize;
    loop {
        i += 1;
        out.push(pc);
        let Some(bp_addr) = bp else { break };
        if !can_protect(bp_addr) {
            break;
        }
        if !can_protect(read_bp(bp_addr).0) {
            break;
        }
        let (next_bp, return_pc) = read_bp(bp_addr);
        pc = return_pc;
        bp = if next_bp == 0 { None } else { Some(next_bp) };
        if !(bp.is_some() && i < POSIX_MAX_BACKTRACE) {
            break;
        }
    }
    out
}

/// Собранный `[pc …]` через [`collect_backtrace`] → строки `printframe`
/// с индексами начиная с 1 (`++i` до первого кадра в оригинале).
pub fn format_backtrace_from_chain<F, P>(
    pc: usize,
    bp: Option<usize>,
    read_bp: F,
    can_protect: P,
    resolver: &dyn SymbolResolver,
) -> String
where
    F: FnMut(usize) -> (usize, usize),
    P: FnMut(usize) -> bool,
{
    let mut out = String::new();
    for (idx, addr) in collect_backtrace(pc, bp, read_bp, can_protect)
        .iter()
        .enumerate()
    {
        out.push_str(&format_frame(idx + 1, *addr, resolver.lookup(*addr).as_ref()));
    }
    out
}

/// Отчёт для сборки полного POSIX-сообщения (порядок оригинала):
/// заголовок → `"Stack backtrace:\n"` → кадры (индексы с 1) →
/// `"Stack dump:\n"` → если страница sp доступна (хоть один mprotect) —
/// 32 слова стека с индексами с 0.
#[derive(Clone, Debug)]
pub struct PosixCrashReport<'a> {
    pub info: &'a SigInfo,
    /// FreeBSD/NetBSD/OpenBSD — заголовок без si_ptr.
    pub bsd_style: bool,
    /// Адреса уже собранного backtrace (см. [`collect_backtrace`]).
    pub trace: &'a [usize],
    /// Слова стека `sp[0..32]`; печатаются только при `stack_readable`.
    pub stack: &'a [usize],
    /// Успех хотя бы одного mprotect страницы sp (условие дампа в оригинале).
    pub stack_readable: bool,
}

/// Собирает полное сообщение POSIX-обработчика в буфер на
/// [`POSIX_MESSAGE_CAP`] байт (в оригинале это тот самый `message[4096]`,
/// который потом уходит в `Msg`/`MSGBOX` и параллельно пишется в fd 2/log).
pub fn build_posix_crash_message(
    report: &PosixCrashReport,
    resolver: &dyn SymbolResolver,
) -> String {
    let mut out = BoundedBuffer::new(POSIX_MESSAGE_CAP);
    out.push_str_truncated(&format_crash_header_posix(report.info, report.bsd_style));
    out.push_str_truncated("Stack backtrace:\n");
    for (idx, addr) in report.trace.iter().enumerate() {
        out.push_str_truncated(&format_frame(
            idx + 1,
            *addr,
            resolver.lookup(*addr).as_ref(),
        ));
    }
    out.push_str_truncated("Stack dump:\n");
    if report.stack_readable {
        for (idx, addr) in report
            .stack
            .iter()
            .take(POSIX_STACK_DUMP_WORDS)
            .enumerate()
        {
            out.push_str_truncated(&format_frame(idx, *addr, resolver.lookup(*addr).as_ref()));
        }
    }
    out.buf
}

/// План финальной части POSIX-обработчика (после записи лога):
/// `if (host.type == HOST_NORMAL) CL_Crashed(); host.state = HOST_CRASHED;
/// host.crashed = true; Sys_Quit();` — безусловный quit, без рекурсия-гарда
/// и без проверки developer (отличие от Windows-ветки).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PosixPostCrashPlan {
    pub client_notified: bool,
    pub set_state_crashed: bool,
    pub set_crashed_flag: bool,
    pub quit: bool,
}

pub fn plan_posix_post_crash(host_kind: HostKind) -> PosixPostCrashPlan {
    PosixPostCrashPlan {
        client_notified: host_kind == HostKind::Normal,
        set_state_crashed: true,
        set_crashed_flag: true,
        quit: true,
    }
}

// ===========================================================================
// Fault context (POSIX): извлечение регистров — stub, требует сырого ucontext
// ===========================================================================

/// dedup: pc/bp/sp, извлечённые из `ucontext_t`/`sigcontext` по таблице
/// в доке модуля.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaultContext {
    pub pc: usize,
    pub bp: Option<usize>,
    pub sp: usize,
}

const ZERO_CONTEXT: FaultContext = FaultContext {
    pc: 0,
    bp: None,
    sp: 0,
};

/// Реальное извлечение pc/bp/sp из сырого glibc `ucontext_t*` (Linux):
/// x86_64 — `uc_mcontext.gregs` по смещению 40 от начала `ucontext_t`,
/// индексы REG_RBP=10, REG_RSP=15, REG_RIP=16 (сверено с
/// `/usr/include/sys/ucontext.h` на хосте); aarch64 — `uc_mcontext.regs[29]`
/// (bp), `sp` и `pc` за массивом regs[31]. NULL и неподдерживаемые
/// арх/ОС → нулевой контекст (без паники): вызывающий обязан проверить pc.
#[allow(unreachable_code)]
pub fn extract_fault_context(ucontext_ptr: usize) -> FaultContext {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        if ucontext_ptr == 0 {
            return ZERO_CONTEXT;
        }
        // SAFETY: вызывающий передаёт валидный ucontext_t от ядра (signal
        // handler); чтения внутри 968-байтной структуры по известным offset.
        let word = |byte_off: usize| -> usize {
            unsafe {
                (ucontext_ptr as *const u8)
                    .add(byte_off)
                    .cast::<usize>()
                    .read_unaligned()
            }
        };
        let bp = word(40 + 10 * 8); // REG_RBP
        return FaultContext {
            pc: word(40 + 16 * 8), // REG_RIP
            bp: if bp == 0 { None } else { Some(bp) },
            sp: word(40 + 15 * 8), // REG_RSP
        };
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    {
        if ucontext_ptr == 0 {
            return ZERO_CONTEXT;
        }
        // glibc aarch64 mcontext_t: regs[31] @+0, sp @+248, pc @+256 (от mcontext@+40).
        let word = |byte_off: usize| -> usize {
            unsafe {
                (ucontext_ptr as *const u8)
                    .add(byte_off)
                    .cast::<usize>()
                    .read_unaligned()
            }
        };
        let bp = word(40 + 29 * 8);
        return FaultContext {
            pc: word(40 + 256),
            bp: if bp == 0 { None } else { Some(bp) },
            sp: word(40 + 248),
        };
    }
    let _ = ucontext_ptr;
    ZERO_CONTEXT
}

// ===========================================================================
// Регистрация: signal-hook style trait-ы (local), Null и Unimplemented бэкенды
// ===========================================================================

/// dedup: номера сигналов. В C используются макросы SIGSEGV/SIGABRT/SIGBUS/
/// SIGILL; числа — Linux x86_64, на других платформах могут отличаться.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CrashSignal {
    Segv,
    Abrt,
    Bus,
    Ill,
}

impl CrashSignal {
    pub fn number(self) -> i32 {
        match self {
            CrashSignal::Segv => 11,
            CrashSignal::Abrt => 6,
            CrashSignal::Bus => 7,
            CrashSignal::Ill => 4,
        }
    }
    /// Порядок установки/восстановления оригинала: SEGV, ABRT, BUS, ILL.
    pub const ALL_IN_ORDER: [CrashSignal; 4] = [
        CrashSignal::Segv,
        CrashSignal::Abrt,
        CrashSignal::Bus,
        CrashSignal::Ill,
    ];
    /// Имя сигнала в стиле C-макросов (`SIGSEGV` и т.д.).
    pub fn name(self) -> &'static str {
        match self {
            CrashSignal::Segv => "SIGSEGV",
            CrashSignal::Abrt => "SIGABRT",
            CrashSignal::Bus => "SIGBUS",
            CrashSignal::Ill => "SIGILL",
        }
    }
    /// Локализованное описание libc `strsignal` для этого номера.
    pub fn description(self) -> String {
        signal_description(self.number())
    }
}

/// Флаги `sigaction`: абстракция `SA_SIGINFO | SA_ONSTACK`.
/// Биты локальные (0b01/0b10), НЕ OS-численные значения SA_*.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SigactionFlags(pub u32);

impl SigactionFlags {
    pub const SIGINFO: SigactionFlags = SigactionFlags(0b01);
    pub const ONSTACK: SigactionFlags = SigactionFlags(0b10);
    pub fn bits(self) -> u32 {
        self.0
    }
    pub fn contains(self, other: SigactionFlags) -> bool {
        self.0 & other.0 == other.0
    }
}

/// Какой обработчик ставится в `sa_sigaction` (оригинал: всегда `Sys_Crash`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalHandlerKind {
    CrashHandler,
}

/// dedup: непрозрачный снимок старого `struct sigaction` (`oldFilter`),
/// возвращаемый `sigaction(sig, &act, &old)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedSigaction {
    pub signal: CrashSignal,
    pub flags: u32,
    pub mask_lo: u64,
    pub restorer_or_handler: usize,
}

/// signal-hook style локальный trait регистрации сигналов (замена libc
/// `sigaction`). Боевая реализация — `LibcSignalRegistrar` (Linux FFI).
pub trait SignalRegistrar {
    /// Аналог `sigaction(signum, &act(Sys_Crash, SA_SIGINFO|SA_ONSTACK), &old)`.
    fn sigaction(
        &mut self,
        signal: CrashSignal,
        flags: SigactionFlags,
        handler: SignalHandlerKind,
    ) -> Result<SavedSigaction, String>;
    /// Аналог `sigaction(signum, saved_old, NULL)`.
    fn restore(&mut self, signal: CrashSignal, saved: &SavedSigaction) -> Result<(), String>;
}

/// `CRASHHANDLER_NULL`-семантика для POSIX-регистратора: установка и
/// восстановление — no-op (как пустые C-функции), возвращает пустой saved.
pub struct NullSignalRegistrar;

impl SignalRegistrar for NullSignalRegistrar {
    fn sigaction(
        &mut self,
        signal: CrashSignal,
        _flags: SigactionFlags,
        _handler: SignalHandlerKind,
    ) -> Result<SavedSigaction, String> {
        Ok(SavedSigaction {
            signal,
            flags: 0,
            mask_lo: 0,
            restorer_or_handler: 0,
        })
    }
    fn restore(&mut self, _signal: CrashSignal, _saved: &SavedSigaction) -> Result<(), String> {
        Ok(())
    }
}

/// Абстрактные `SigactionFlags` → OS-биты Linux (`SA_SIGINFO`/`SA_ONSTACK`).
#[cfg(unix)]
fn os_sigaction_flags(flags: SigactionFlags) -> usize {
    let mut out = 0usize;
    if flags.contains(SigactionFlags::SIGINFO) {
        out |= SA_SIGINFO_OS;
    }
    if flags.contains(SigactionFlags::ONSTACK) {
        out |= SA_ONSTACK_OS;
    }
    out
}

/// Собрать glibc `struct sigaction` (19 u64-слов) по layout хоста.
#[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
fn make_sigaction_buf(handler: usize, flags_os: usize, mask_lo: u64) -> [u64; SIGACTION_WORDS] {
    let mut buf = [0u64; SIGACTION_WORDS];
    buf[0] = handler as u64; // sa_sigaction / sa_handler
    #[cfg(target_arch = "x86_64")]
    {
        buf[1] = mask_lo; // sa_mask, первые 64 бита
        buf[17] = flags_os as u64; // sa_flags @136 (int + padding)
    }
    #[cfg(target_arch = "aarch64")]
    {
        buf[1] = flags_os as u64; // generic layout: handler, flags, restorer, mask
        buf[3] = mask_lo;
    }
    buf
}

/// Разобрать сохранённый glibc `struct sigaction` в `SavedSigaction`.
#[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
fn parse_sigaction_buf(signal: CrashSignal, buf: &[u64; SIGACTION_WORDS]) -> SavedSigaction {
    #[cfg(target_arch = "x86_64")]
    let flags = buf[17] as u32;
    #[cfg(target_arch = "aarch64")]
    let flags = buf[1] as u32;
    #[cfg(target_arch = "x86_64")]
    let mask_lo = buf[1];
    #[cfg(target_arch = "aarch64")]
    let mask_lo = buf[3];
    SavedSigaction {
        signal,
        flags,
        mask_lo,
        restorer_or_handler: buf[0] as usize,
    }
}

/// Реальный регистратор: прямой `extern "C" sigaction(2)` (Linux x86_64/aarch64,
/// layout сверен с glibc-заголовками хоста). Ставит `posix_signal_handler`
/// с `SA_SIGINFO|SA_ONSTACK`, возвращает предыдущий action; `restore`
/// реконструирует action из `SavedSigaction` (handler/flags/mask_lo —
/// restorer glibc поставит сам, т.к. `SA_RESTORER` не выставлен).
/// На прочих платформах/архах — честный `Err` (без паники).
pub struct UnimplementedSignalRegistrar;

/// Новое говорящее имя того же реального Linux-регистратора (primary —
/// старое имя из PASS 1, чтобы не ломать value-использование).
pub type LibcSignalRegistrar = UnimplementedSignalRegistrar;

#[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
fn call_sigaction(
    signal: CrashSignal,
    act: *const c_void,
    want_old: bool,
) -> Result<SavedSigaction, String> {
    let mut old = [0u64; SIGACTION_WORDS];
    let old_ptr = if want_old {
        old.as_mut_ptr() as *mut c_void
    } else {
        std::ptr::null_mut()
    };
    let rc = unsafe { sigaction(signal.number(), act, old_ptr) };
    if rc != 0 {
        return Err(format!(
            "sigaction({} {}): {}",
            signal.number(),
            signal.name(),
            std::io::Error::last_os_error()
        ));
    }
    Ok(parse_sigaction_buf(signal, &old))
}

#[cfg(all(test, target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
fn current_handler_addr(signal: CrashSignal) -> usize {
    let mut old = [0u64; SIGACTION_WORDS];
    let rc = unsafe {
        sigaction(
            signal.number(),
            std::ptr::null(),
            old.as_mut_ptr() as *mut c_void,
        )
    };
    if rc != 0 {
        usize::MAX
    } else {
        old[0] as usize
    }
}

impl SignalRegistrar for UnimplementedSignalRegistrar {
    fn sigaction(
        &mut self,
        signal: CrashSignal,
        flags: SigactionFlags,
        handler: SignalHandlerKind,
    ) -> Result<SavedSigaction, String> {
        #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
        {
            let handler_addr = match handler {
                SignalHandlerKind::CrashHandler => {
                    let f: extern "C" fn(c_int, *mut c_void, *mut c_void) =
                        posix_signal_handler;
                    f as usize
                }
            };
            let act = make_sigaction_buf(handler_addr, os_sigaction_flags(flags), 0);
            return call_sigaction(signal, act.as_ptr() as *const c_void, true);
        }
        #[allow(unreachable_code)]
        {
            let _ = (flags, handler);
            Err(format!(
                "sigaction: unsupported platform for raw glibc layout (target_os={}, arch={})",
                std::env::consts::OS,
                std::env::consts::ARCH
            ))
        }
    }
    fn restore(&mut self, signal: CrashSignal, saved: &SavedSigaction) -> Result<(), String> {
        #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
        {
            let act = make_sigaction_buf(
                saved.restorer_or_handler,
                saved.flags as usize,
                saved.mask_lo,
            );
            let _ = call_sigaction(signal, act.as_ptr() as *const c_void, false)?;
            return Ok(());
        }
        #[allow(unreachable_code)]
        {
            let _ = saved;
            Err(format!(
                "sigaction restore: unsupported platform (target_os={}, arch={})",
                std::env::consts::OS,
                std::env::consts::ARCH
            ))
        }
    }
}

/// Состояние POSIX-установки: единственный `old_filter` как глобальный
/// `struct sigaction oldFilter` оригинала. ВАЖНО (баг оригинала): каждый из
/// четырёх `sigaction(…, &oldFilter)` перезаписывает его, так что после
/// установки там лежит только конфиг SIGILL, и `Sys_RestoreCrashHandler`
/// ставит его всем четырём сигналам. Воспроизводим этот баг точно;
/// per-signal вариант — кандидаты в NEEDS (см. SUMMARY.md).
#[derive(Clone, Debug, Default)]
pub struct PosixCrashHandlerState {
    pub old_filter: Option<SavedSigaction>,
}

impl PosixCrashHandlerState {
    pub fn new() -> Self {
        PosixCrashHandlerState { old_filter: None }
    }

    /// `Sys_SetupCrashHandler`: SEGV, ABRT, BUS, ILL с
    /// `SA_SIGINFO | SA_ONSTACK`, handler = Sys_Crash, результат каждого
    /// вызова перезаписывает `old_filter`. Отличие от C: ошибки
    /// пробрасываются (`?`), оригинал коды возврата sigaction игнорировал.
    pub fn setup(&mut self, registrar: &mut dyn SignalRegistrar) -> Result<(), String> {
        let flags = SigactionFlags(SigactionFlags::SIGINFO.bits() | SigactionFlags::ONSTACK.bits());
        for signal in CrashSignal::ALL_IN_ORDER {
            let old = registrar.sigaction(signal, flags, SignalHandlerKind::CrashHandler)?;
            self.old_filter = Some(old);
        }
        Ok(())
    }

    /// `Sys_RestoreCrashHandler`: если `oldFilter` задан — ставит его
    /// (один и тот же) всем четырём сигналам; иначе no-op.
    pub fn restore(&mut self, registrar: &mut dyn SignalRegistrar) -> Result<(), String> {
        if let Some(saved) = self.old_filter.clone() {
            for signal in CrashSignal::ALL_IN_ORDER {
                registrar.restore(signal, &saved)?;
            }
        }
        Ok(())
    }
}

/// `CRASHHANDLER_NULL`: `Sys_SetupCrashHandler` — заглушка no-op.
pub fn setup_crash_handler_null() {}
/// `CRASHHANDLER_NULL`: `Sys_RestoreCrashHandler` — заглушка no-op.
pub fn restore_crash_handler_null() {}

// ===========================================================================
// Windows-регистрация: trait (замена SetUnhandledExceptionFilter и др.)
// ===========================================================================

/// dedup: непрозрачный снимок старого top-level exception filter
/// (`LPTOP_LEVEL_EXCEPTION_FILTER oldFilter`); None на уровне state —
/// старого фильтра не было (NULL в C).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedExceptionFilter {
    pub id: usize,
}

/// Какой фильтр ставится: оригинал всегда `Sys_Crash`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowsExceptionFilterKind {
    SysCrash,
}

/// Windows-аналоги системных вызовов установки краш-обработчика.
/// Боевой Win32/DbgHelp-бэкенд в этом порте отсутствует — см.
/// `UnsupportedExceptionFilterRegistrar` (cfg-gated `Err`, без паник).
pub trait ExceptionFilterRegistrar {
    /// `SetErrorMode(SEM_FAILCRITICALERRORS)` — no abort/retry/fail errors.
    fn set_error_mode_no_critical(&mut self) -> Result<(), String>;
    /// `SetUnhandledExceptionFilter(Sys_Crash)`; возвращает ПРЕДЫДУЩИЙ фильтр.
    fn set_unhandled_exception_filter(
        &mut self,
        filter: WindowsExceptionFilterKind,
    ) -> Result<Option<SavedExceptionFilter>, String>;
    /// `SetUnhandledExceptionFilter(oldFilter)`.
    fn restore_filter(&mut self, saved: &SavedExceptionFilter) -> Result<(), String>;
    /// `GetModuleHandle(NULL)` → `host.hInst`.
    fn module_handle_null(&mut self) -> Result<usize, String>;
}

/// Null-бэкенд: установка ничего не делает, модуль-хэндл = 0.
pub struct NullExceptionFilterRegistrar;

impl ExceptionFilterRegistrar for NullExceptionFilterRegistrar {
    fn set_error_mode_no_critical(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn set_unhandled_exception_filter(
        &mut self,
        _filter: WindowsExceptionFilterKind,
    ) -> Result<Option<SavedExceptionFilter>, String> {
        Ok(None)
    }
    fn restore_filter(&mut self, _saved: &SavedExceptionFilter) -> Result<(), String> {
        Ok(())
    }
    fn module_handle_null(&mut self) -> Result<usize, String> {
        Ok(0)
    }
}

fn win32_unavailable(what: &str) -> String {
    format!(
        "{what}: Win32/DbgHelp недоступен в этой сборке порта (target_os={})",
        std::env::consts::OS
    )
}

/// Windows-only бэкенд: все операции — cfg-gated `Err` (DbgHelp/`SetErrorMode`/
/// `SetUnhandledExceptionFilter`/`GetModuleHandle` в Linux-сборке не вызываются,
/// а на Windows требуют отдельной Win32-реализации — паник нет).
pub struct UnimplementedExceptionFilterRegistrar;

/// Новое говорящее имя того же типа (primary — имя из PASS 1).
pub type UnsupportedExceptionFilterRegistrar = UnimplementedExceptionFilterRegistrar;

impl ExceptionFilterRegistrar for UnimplementedExceptionFilterRegistrar {
    fn set_error_mode_no_critical(&mut self) -> Result<(), String> {
        Err(win32_unavailable("SetErrorMode(SEM_FAILCRITICALERRORS)"))
    }
    fn set_unhandled_exception_filter(
        &mut self,
        _filter: WindowsExceptionFilterKind,
    ) -> Result<Option<SavedExceptionFilter>, String> {
        Err(win32_unavailable("SetUnhandledExceptionFilter(Sys_Crash)"))
    }
    fn restore_filter(&mut self, _saved: &SavedExceptionFilter) -> Result<(), String> {
        Err(win32_unavailable("SetUnhandledExceptionFilter(oldFilter)"))
    }
    fn module_handle_null(&mut self) -> Result<usize, String> {
        Err(win32_unavailable("GetModuleHandle(NULL)"))
    }
}

/// Состояние Windows-установки: `oldFilter` + `host.hInst`.
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsCrashHandlerState {
    pub old_filter: Option<SavedExceptionFilter>,
    pub module_handle: usize,
}

impl WindowsCrashHandlerState {
    pub fn new() -> Self {
        WindowsCrashHandlerState {
            old_filter: None,
            module_handle: 0,
        }
    }

    /// `Sys_SetupCrashHandler` (Windows): сначала
    /// `SetErrorMode(SEM_FAILCRITICALERRORS)`, затем
    /// `oldFilter = SetUnhandledExceptionFilter(Sys_Crash)`,
    /// затем `host.hInst = GetModuleHandle(NULL)`.
    pub fn setup(&mut self, registrar: &mut dyn ExceptionFilterRegistrar) -> Result<(), String> {
        registrar.set_error_mode_no_critical()?;
        self.old_filter =
            registrar.set_unhandled_exception_filter(WindowsExceptionFilterKind::SysCrash)?;
        self.module_handle = registrar.module_handle_null()?;
        Ok(())
    }

    /// `Sys_RestoreCrashHandler` (Windows): `if (oldFilter)
    /// SetUnhandledExceptionFilter(oldFilter);` — при отсутствии
    /// старого фильтра (None) ничего не делает.
    pub fn restore(&mut self, registrar: &mut dyn ExceptionFilterRegistrar) -> Result<(), String> {
        if let Some(old) = self.old_filter {
            registrar.restore_filter(&old)?;
        }
        Ok(())
    }
}

// ===========================================================================
// Точки входа обработчиков: Linux/F​FI-реализация POSIX, Windows — no-op
// ===========================================================================

/// Рекурсия-гард обработчика: повторный вход (падение внутри дампа) → `_exit`.
static POSIX_HANDLER_ACTIVE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Разбор сырого `siginfo_t` (Linux 64/32): signo@0, errno@4(+pad@12 на LP64),
/// code@8, si_addr@16 (LP64) / @12 (ILP32), si_ptr@24 / @16.
#[cfg(unix)]
fn siginfo_from_raw(sig: c_int, info: *const c_void) -> SigInfo {
    if info.is_null() {
        return SigInfo {
            signal: sig,
            err_no: 0,
            code: 0,
            addr: 0,
            ptr: 0,
        };
    }
    let base = info as *const u8;
    let read_i32 = |off: usize| -> i32 {
        unsafe { base.add(off).cast::<i32>().read_unaligned() }
    };
    let read_usize = |off: usize| -> usize {
        unsafe { base.add(off).cast::<usize>().read_unaligned() }
    };
    let (addr_off, ptr_off) = if cfg!(target_pointer_width = "64") {
        (16usize, 24usize)
    } else {
        (12usize, 16usize)
    };
    SigInfo {
        signal: read_i32(0),
        err_no: read_i32(4),
        code: read_i32(8),
        addr: read_usize(addr_off),
        ptr: read_usize(ptr_off),
    }
}

/// `extern "C"`-точка, регистрируемая как `sa_sigaction` (`SA_SIGINFO`):
/// парсит siginfo/ucontext и уходит в `run_posix_sys_crash` (расходится).
#[cfg(unix)]
extern "C" fn posix_signal_handler(sig: c_int, info: *mut c_void, ctx: *mut c_void) {
    let parsed = siginfo_from_raw(sig, info as *const c_void);
    let fault = extract_fault_context(ctx as usize);
    run_posix_sys_crash(&parsed, &fault);
}

#[cfg(unix)]
fn write_all_fd2(bytes: &[u8]) {
    let mut off = 0usize;
    while off < bytes.len() {
        let n = unsafe { write(2, bytes.as_ptr().add(off) as *const c_void, bytes.len() - off) };
        if n <= 0 {
            break;
        }
        off += n as usize;
    }
}

/// `mprotect` страницы адреса в PROT_READ-вариантах оригинала.
/// Выравнивание — корректное 64-битное (`addr & ~(pagesize-1)`), НЕ
/// 32-битное усечение `(int)ptr` из C (чистая `page_align_up` его сохраняет).
#[cfg(unix)]
fn try_mprotect_readable(addr: usize, pagesize: usize) -> bool {
    if addr == 0 || pagesize == 0 {
        return false;
    }
    let page = addr & !(pagesize - 1);
    for prot in [1i32, 3, 5, 7] {
        // PROT_READ, PROT_READ|PROT_WRITE, PROT_READ|PROT_EXEC, RWX
        if unsafe { mprotect(page as *mut c_void, pagesize, prot) } == 0 {
            return true;
        }
    }
    false
}

#[cfg(unix)]
fn valid_signal_or_segv(signal: i32) -> i32 {
    if (1..=64).contains(&signal) {
        signal
    } else {
        11 // SIGSEGV (Linux)
    }
}

/// POSIX `Sys_Crash(int, siginfo_t*, void*)` — боевой обработчик (Linux/Unix):
/// 1) заголовок сразу в fd 2 (`write`), `fflush(NULL)` — все потоки;
/// 2) обход BP-цепочки от `ctx` (`collect_backtrace` + реальный `mprotect`
///    и volatile-чтения bp[0]/bp[1]); если цепочка дала ≤1 кадра — fallback
///    на libc `backtrace()`;
/// 3) дамп до 32 слов стека от `ctx.sp` (при успешном mprotect страницы sp);
/// 4) символы — `DlAddrResolver` (`dladdr`), сообщение — `build_posix_crash_message`,
///    остаток после заголовка пишется в fd 2 (engine log-fd/`Msg`/`MSGBOX`/
///    `CL_Crashed`/`Sys_Quit` — движковые эффекты, здесь заменены сбросом
///    обработчика в SIG_DFL и `raise(sig)` с `_exit`-fallback'ом);
/// 5) рекурсия-гард: повторный вход сразу `_exit(128+sig)`.
/// На не-Unix: `process::exit(128+sig)`. Функция расходится (`-> !`).
pub fn run_posix_sys_crash(info: &SigInfo, ctx: &FaultContext) -> ! {
    #[cfg(unix)]
    {
        let sig = valid_signal_or_segv(info.signal);
        if POSIX_HANDLER_ACTIVE.swap(true, std::sync::atomic::Ordering::SeqCst) {
            unsafe { _exit(128 + sig) }
        }
        let header = format_crash_header_posix(info, false); // Linux: с si_ptr
        write_all_fd2(header.as_bytes()); // safe actions first
        unsafe {
            let _ = fflush(std::ptr::null_mut()); // fflush(stdout)+fflush(stderr)
        }
        let pagesize = {
            let v = unsafe { sysconf(SC_PAGESIZE) };
            if v > 0 {
                v as usize
            } else {
                4096
            }
        };
        let read_bp = |bp: usize| -> (usize, usize) {
            if bp == 0 {
                (0, 0)
            } else {
                // SAFETY: bp — из fault-контекста; страница предварительно
                // проверена can_protect в collect_backtrace (как в оригинале).
                unsafe {
                    // read_unaligned: bp из чужого стека может быть не выровнен
                    // (volatile-read в debug-сборке паникует на precondition).
                    let p = bp as *const usize;
                    (
                        std::ptr::read_unaligned(p),
                        std::ptr::read_unaligned(p.add(1)),
                    )
                }
            }
        };
        let mut trace = collect_backtrace(ctx.pc, ctx.bp, read_bp, |a| {
            try_mprotect_readable(a, pagesize)
        });
        if trace.len() <= 1 {
            let bt = raw_backtrace(32);
            if bt.len() > trace.len() {
                trace = bt;
            }
        }
        let stack_words: Vec<usize> =
            if ctx.sp != 0 && try_mprotect_readable(ctx.sp, pagesize) {
                (0..POSIX_STACK_DUMP_WORDS)
                    .map(|i| unsafe {
                        std::ptr::read_unaligned((ctx.sp as *const usize).add(i))
                    })
                    .collect()
            } else {
                Vec::new()
            };
        let resolver = DlAddrResolver;
        let report = PosixCrashReport {
            info,
            bsd_style: false,
            trace: &trace,
            stack: &stack_words,
            stack_readable: !stack_words.is_empty(),
        };
        let message = build_posix_crash_message(&report, &resolver);
        let rest = message.strip_prefix(&header).unwrap_or(&message);
        write_all_fd2(rest.as_bytes());
        // Сброс в SIG_DFL и повторная подача сигнала: процесс умирает от
        // исходного сигнала (core/статус), а не через движковый Sys_Quit.
        #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
        {
            let act = make_sigaction_buf(0, 0, 0);
            let _ = call_sigaction_values(sig, &act);
        }
        unsafe {
            let _ = raise(sig);
            _exit(128 + sig);
        }
    }
    #[cfg(not(unix))]
    {
        let sig = if (1..=64).contains(&info.signal) {
            info.signal
        } else {
            11
        };
        std::process::exit(128 + sig);
    }
}

/// Установить нулевой action (SIG_DFL) для сырого номера сигнала.
#[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
fn call_sigaction_values(sig: i32, act: &[u64; SIGACTION_WORDS]) -> Result<(), String> {
    let rc = unsafe { sigaction(sig, act.as_ptr() as *const c_void, std::ptr::null_mut()) };
    if rc != 0 {
        return Err(format!(
            "sigaction({sig}) reset: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

/// Windows `Sys_Crash(PEXCEPTION_POINTERS)`: DbgHelp-обход (`StackWalk64`/`Sym*`)
/// в этой сборке отсутствует (Linux-порт); не-DbgHelp ветка оригинала —
/// `format_windows_warn` в stderr + `EXCEPTION_CONTINUE_EXECUTION`.
/// Управляющая логика движка — в [`plan_windows_crash`].
pub fn run_windows_sys_crash(exception_address: usize, exception_code: u32) -> i32 {
    eprintln!("{}", format_windows_warn(exception_address, exception_code));
    EXCEPTION_CONTINUE_EXECUTION
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StaticResolver(Vec<(usize, DlInfo)>);
    impl SymbolResolver for StaticResolver {
        fn lookup(&self, addr: usize) -> Option<DlInfo> {
            self.0
                .iter()
                .find(|(a, _)| *a == addr)
                .map(|(_, d)| d.clone())
        }
    }

    #[test]
    fn ptr_formatting() {
        assert_eq!(format_c_ptr(0), "(nil)");
        assert_eq!(format_c_ptr(0x401000), "0x401000");
    }

    #[test]
    fn bounded_buffer_truncates() {
        let mut b = BoundedBuffer::new(5);
        assert_eq!(b.push_str_truncated("abc"), 3);
        assert_eq!(b.push_str_truncated("defgh"), 2);
        assert_eq!(b.as_str(), "abcde");
        assert_eq!(b.remaining(), 0);
    }

    #[test]
    fn printframe_three_variants() {
        let with_sym = DlInfo {
            symbol: Some("foo".into()),
            symbol_addr: 0x1000,
            module: "/lib/x.so".into(),
        };
        assert_eq!(
            format_frame(1, 0x1010, Some(&with_sym)),
            " 1: 0x1010 <foo+16> (/lib/x.so)\n"
        );
        let no_sym = DlInfo {
            symbol: None,
            symbol_addr: 0,
            module: "/lib/x.so".into(),
        };
        assert_eq!(
            format_frame(12, 0x2000, Some(&no_sym)),
            "12: 0x2000 (/lib/x.so)\n"
        );
        assert_eq!(format_frame(128, 0x3000, None), "128: 0x3000\n");
    }

    #[test]
    fn module_name_strict_lower_bound_and_len() {
        let mods = vec![ModuleInfo {
            base: 0x1000,
            size: 0x1000,
            name: "xash".into(),
        }];
        // addr == base: условие (address > base) ложно → "???"
        assert_eq!(module_name_for(&mods, 0x1000, 64), "???");
        assert_eq!(module_name_for(&mods, 0x1001, 64), "xash");
        // addr == base+size: верхняя граница строгая → "???"
        assert_eq!(module_name_for(&mods, 0x2000, 64), "???");
        // len < 3 → пусто и длина 0
        assert_eq!(module_name_for(&mods, 0x1001, 2), "");
        assert_eq!(module_name_written_len(&mods, 0x1001, 2), 0);
        assert_eq!(module_name_written_len(&mods, 0x9999, 64), 3);
    }

    #[test]
    fn windows_trace_formatting() {
        let line = LineInfo {
            file: "common.c".into(),
            line_number: 42,
            displacement: 7,
        };
        let frames = vec![WinFrame {
            pc: 0x1005,
            symbol: Some("Sys_Crash".into()),
            line: Some(line.clone()),
        }];
        let mods = vec![ModuleInfo {
            base: 0x1000,
            size: 0x1000,
            name: "xash.dll".into(),
        }];
        let s = format_windows_stack_trace(
            0xdead,
            0xc0000005,
            Some(&line),
            None,
            None,
            &frames,
            &mods,
        );
        assert_eq!(
            s,
            "Sys_Crash: address 0xdead, code 0xc0000005\nException: common.c:42:7\n 0 0x1005 Sys_Crash (common.c:42:7) (xash.dll)\n"
        );
    }

    #[test]
    fn windows_warn_swapped_args() {
        assert_eq!(
            format_windows_warn(0x1111, 0x2222),
            "Sys_Crash: call 0x1111 at address 0x2222"
        );
    }

    #[test]
    fn windows_plan_branches() {
        // уже crashed: только делегирование/continue
        let p = plan_windows_crash(true, HostKind::Normal, 1, true, true);
        assert!(!p.set_crashed_flag && !p.traced && !p.quit);
        assert_eq!(p.result, WindowsCrashResult::DelegateToOldFilter);
        // developer<=0: quit, старый фильтр НЕ вызывается
        let p = plan_windows_crash(false, HostKind::Normal, 0, true, true);
        assert!(p.quit && p.client_notified && p.traced && !p.destroy_console);
        assert_eq!(p.result, WindowsCrashResult::QuitContinueExecution);
        assert_eq!(p.result.code(Some(123)), EXCEPTION_CONTINUE_EXECUTION);
        // dedicated + developer>0 + нет старого: state crashed, destroy console
        let p = plan_windows_crash(false, HostKind::Dedicated, 2, false, false);
        assert!(p.set_state_crashed && !p.client_notified && p.warned && p.destroy_console);
        assert_eq!(p.result, WindowsCrashResult::ContinueExecution);
    }

    #[test]
    fn posix_header_linux_vs_bsd() {
        let info = SigInfo {
            signal: 11,
            err_no: 0,
            code: 1,
            addr: 0x40,
            ptr: 0x99,
        };
        assert_eq!(
            format_crash_header_posix(&info, false),
            "Sys_Crash: signal 11, err 0 with code 1 at 0x40 0x99\n"
        );
        assert_eq!(
            format_crash_header_posix(&info, true),
            "Sys_Crash: signal 11, err 0 with code 1 at 0x40\n"
        );
    }

    #[test]
    fn page_align_up_truncates_like_int_cast() {
        assert_eq!(page_align_up(0x1001, 0x1000), 0x2000);
        assert_eq!(page_align_up(0x1000, 0x1000), 0x1000);
        // (int) усечение: старший бит/старшие разряды отрезаются
        assert_eq!(page_align_up(0x1_0000_0800, 0x1000), 0x1000);
        assert_eq!(page_align_up(0x1234, 0), 0x1234);
    }

    #[test]
    fn collect_backtrace_chain_and_protect_failure() {
        // bp 0x5000 -> (bp=0x6000, ret=0x2000); bp 0x6000 -> (bp=0, ret=0x3000)
        let read = |bp: usize| -> (usize, usize) {
            match bp {
                0x5000 => (0x6000, 0x2000),
                0x6000 => (0, 0x3000),
                _ => (0, 0),
            }
        };
        let addrs = collect_backtrace(0x1000, Some(0x5000), read, |_| true);
        assert_eq!(addrs, vec![0x1000, 0x2000]);
        // mprotect страницы bp[0] провалился → стоп после первого кадра
        let addrs2 = collect_backtrace(
            0x1000,
            Some(0x5000),
            |bp: usize| match bp {
                0x5000 => (0x6000, 0x2000),
                _ => (0, 0),
            },
            |a: usize| a != 0x6000,
        );
        assert_eq!(addrs2, vec![0x1000]);
        // bp отсутствует на входе: один кадр и стоп
        let addrs3 = collect_backtrace(0x1000, None, |_| (0, 0), |_| true);
        assert_eq!(addrs3, vec![0x1000]);
    }

    #[test]
    fn posix_full_message_layout() {
        let info = SigInfo {
            signal: 11,
            err_no: 0,
            code: 1,
            addr: 0x40,
            ptr: 0x99,
        };
        let resolver = StaticResolver(vec![(
            0x1000,
            DlInfo {
                symbol: Some("main".into()),
                symbol_addr: 0x1000,
                module: "xash".into(),
            },
        )]);
        let report = PosixCrashReport {
            info: &info,
            bsd_style: false,
            trace: &[0x1000, 0x2000],
            stack: &[0x3000],
            stack_readable: true,
        };
        let s = build_posix_crash_message(&report, &resolver);
        assert_eq!(
            s,
            "Sys_Crash: signal 11, err 0 with code 1 at 0x40 0x99\nStack backtrace:\n 1: 0x1000 <main+0> (xash)\n 2: 0x2000\nStack dump:\n 0: 0x3000\n"
        );
        // stack не читается → дамп пуст после заголовка секции
        let report2 = PosixCrashReport {
            stack_readable: false,
            ..report.clone()
        };
        let s2 = build_posix_crash_message(&report2, &resolver);
        assert!(s2.ends_with("Stack dump:\n"));
        // posix post-crash план
        let p = plan_posix_post_crash(HostKind::Normal);
        assert!(p.client_notified && p.quit && p.set_state_crashed);
    }

    #[derive(Default)]
    struct RecordingRegistrar {
        installed: Vec<CrashSignal>,
        restored: Vec<(CrashSignal, CrashSignal)>,
    }
    impl SignalRegistrar for RecordingRegistrar {
        fn sigaction(
            &mut self,
            signal: CrashSignal,
            flags: SigactionFlags,
            handler: SignalHandlerKind,
        ) -> Result<SavedSigaction, String> {
            assert!(flags.contains(SigactionFlags::SIGINFO));
            assert!(flags.contains(SigactionFlags::ONSTACK));
            assert_eq!(handler, SignalHandlerKind::CrashHandler);
            self.installed.push(signal);
            Ok(SavedSigaction {
                signal,
                flags: flags.bits(),
                mask_lo: 0,
                restorer_or_handler: 0,
            })
        }
        fn restore(&mut self, signal: CrashSignal, saved: &SavedSigaction) -> Result<(), String> {
            self.restored.push((signal, saved.signal));
            Ok(())
        }
    }

    #[test]
    fn posix_setup_order_and_single_old_filter_bug() {
        let mut state = PosixCrashHandlerState::new();
        let mut rec = RecordingRegistrar::default();
        state.setup(&mut rec).unwrap();
        assert_eq!(
            rec.installed,
            vec![
                CrashSignal::Segv,
                CrashSignal::Abrt,
                CrashSignal::Bus,
                CrashSignal::Ill
            ]
        );
        // баг оригинала: old_filter перезаписан, остался только от SIGILL
        assert_eq!(state.old_filter.as_ref().unwrap().signal, CrashSignal::Ill);
        state.restore(&mut rec).unwrap();
        assert_eq!(rec.restored.len(), 4);
        assert!(rec.restored.iter().all(|(_, s)| *s == CrashSignal::Ill));
        // null-registrar: no-op
        let mut null = NullSignalRegistrar;
        let mut st2 = PosixCrashHandlerState::new();
        st2.setup(&mut null).unwrap();
        st2.restore(&mut null).unwrap();
        setup_crash_handler_null();
        restore_crash_handler_null();
    }

    #[derive(Default)]
    struct RecordingWinRegistrar {
        calls: Vec<&'static str>,
    }
    impl ExceptionFilterRegistrar for RecordingWinRegistrar {
        fn set_error_mode_no_critical(&mut self) -> Result<(), String> {
            self.calls.push("errmode");
            Ok(())
        }
        fn set_unhandled_exception_filter(
            &mut self,
            filter: WindowsExceptionFilterKind,
        ) -> Result<Option<SavedExceptionFilter>, String> {
            assert_eq!(filter, WindowsExceptionFilterKind::SysCrash);
            self.calls.push("setfilter");
            Ok(Some(SavedExceptionFilter { id: 7 }))
        }
        fn restore_filter(&mut self, saved: &SavedExceptionFilter) -> Result<(), String> {
            assert_eq!(saved.id, 7);
            self.calls.push("restore");
            Ok(())
        }
        fn module_handle_null(&mut self) -> Result<usize, String> {
            self.calls.push("module");
            Ok(0x400000)
        }
    }

    #[test]
    fn windows_setup_restore_order() {
        let mut state = WindowsCrashHandlerState::new();
        let mut rec = RecordingWinRegistrar::default();
        state.setup(&mut rec).unwrap();
        assert_eq!(rec.calls, vec!["errmode", "setfilter", "module"]);
        assert_eq!(state.module_handle, 0x400000);
        assert_eq!(state.old_filter.unwrap().id, 7);
        state.restore(&mut rec).unwrap();
        assert_eq!(rec.calls.last().unwrap(), &"restore");
        // restore без старого фильтра — no-op (null-registrar возвращает None)
        let mut null = NullExceptionFilterRegistrar;
        let mut st = WindowsCrashHandlerState::new();
        st.setup(&mut null).unwrap();
        st.restore(&mut null).unwrap();
        assert!(st.old_filter.is_none());
    }

    // --- REALIZATION: Linux FFI ---

    #[test]
    fn signal_names_and_descriptions() {
        assert_eq!(CrashSignal::Segv.name(), "SIGSEGV");
        assert_eq!(CrashSignal::Abrt.name(), "SIGABRT");
        assert_eq!(CrashSignal::Bus.name(), "SIGBUS");
        assert_eq!(CrashSignal::Ill.name(), "SIGILL");
        assert_eq!(CrashSignal::Ill.number(), 4);
        let d = signal_description(11);
        assert!(!d.is_empty());
        #[cfg(unix)]
        assert!(d.contains("Segmentation") || d.contains("SIGSEGV"), "strsignal: {d}");
        assert_eq!(CrashSignal::Segv.description(), d);
    }

    #[test]
    fn win_registrar_is_err_not_panic() {
        let mut r = UnimplementedExceptionFilterRegistrar;
        assert!(r.set_error_mode_no_critical().is_err());
        assert!(r
            .set_unhandled_exception_filter(WindowsExceptionFilterKind::SysCrash)
            .is_err());
        assert!(r
            .restore_filter(&SavedExceptionFilter { id: 7 })
            .is_err());
        assert!(r.module_handle_null().is_err());
        assert_eq!(
            run_windows_sys_crash(0x1111, 0x2222),
            EXCEPTION_CONTINUE_EXECUTION
        );
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn extract_fault_context_x86_64_glibc_layout() {
        let mut buf = vec![0u8; 968]; // sizeof(ucontext_t) glibc x86_64
        let put = |off: usize, val: u64, b: &mut [u8]| {
            b[off..off + 8].copy_from_slice(&val.to_le_bytes());
        };
        // uc_mcontext @40; gregs: REG_RBP=10, REG_RSP=15, REG_RIP=16
        put(40 + 10 * 8, 0x5000, &mut buf);
        put(40 + 15 * 8, 0x7000, &mut buf);
        put(40 + 16 * 8, 0x401000, &mut buf);
        let ctx = extract_fault_context(buf.as_ptr() as usize);
        assert_eq!(ctx.pc, 0x401000);
        assert_eq!(ctx.bp, Some(0x5000));
        assert_eq!(ctx.sp, 0x7000);
        assert_eq!(extract_fault_context(0), ZERO_CONTEXT);
    }

    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    #[test]
    fn extract_fault_context_aarch64_glibc_layout() {
        let mut buf = vec![0u8; 1024];
        let put = |off: usize, val: u64, b: &mut [u8]| {
            b[off..off + 8].copy_from_slice(&val.to_le_bytes());
        };
        put(40 + 29 * 8, 0x5000, &mut buf); // regs[29]
        put(40 + 248, 0x7000, &mut buf); // sp
        put(40 + 256, 0x401000, &mut buf); // pc
        let ctx = extract_fault_context(buf.as_ptr() as usize);
        assert_eq!(ctx.pc, 0x401000);
        assert_eq!(ctx.bp, Some(0x5000));
        assert_eq!(ctx.sp, 0x7000);
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    #[test]
    fn libc_sigaction_round_trip_real() {
        let mut reg = UnimplementedSignalRegistrar;
        let flags = SigactionFlags(SigactionFlags::SIGINFO.bits() | SigactionFlags::ONSTACK.bits());
        let saved = reg
            .sigaction(CrashSignal::Ill, flags, SignalHandlerKind::CrashHandler)
            .unwrap();
        assert_eq!(saved.signal, CrashSignal::Ill);
        // прежний action на свежем тестовом процессе — SIG_DFL(0)/SIG_IGN(1)
        assert!(saved.restorer_or_handler <= 1, "old={:#x}", saved.restorer_or_handler);
        let during = current_handler_addr(CrashSignal::Ill);
        assert!(during != 0 && during != 1 && during != usize::MAX, "handler={during:#x}");
        reg.restore(CrashSignal::Ill, &saved).unwrap();
        assert_eq!(current_handler_addr(CrashSignal::Ill), saved.restorer_or_handler);
        // новое имя типа — тот же реальный регистратор
        let _alias: LibcSignalRegistrar = UnimplementedSignalRegistrar;
    }

    #[cfg(unix)]
    #[test]
    fn backtrace_ffi_nonempty() {
        let raw = raw_backtrace(8);
        assert!(!raw.is_empty());
        assert!(raw.iter().all(|&a| a != 0));
        let syms = backtrace_symbol_strings(8);
        assert!(!syms.is_empty());
        assert!(
            syms.iter().any(|s| s.contains("w2_b042")),
            "symbols should mention this crate: {syms:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn dladdr_resolver_real_lookup() {
        let bt = raw_backtrace(4);
        assert!(!bt.is_empty());
        let info = DlAddrResolver.lookup(bt[0]).expect("dladdr on own text addr");
        assert!(!info.module.is_empty(), "module path from dladdr");
    }
}
