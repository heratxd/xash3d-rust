//! Порт `xash3d/engine/common/system.c` (927 строк) + `system.h` (144 строки) —
//! платформенный слой `Sys_*`.
//!
//! Что здесь:
//! - время: [`Sys_DoubleTime`] на `std::time::Instant` (семантика вариантов
//!   SDL/Win32 — секунды с первого вызова) + чистые хелперы
//!   [`perf_counter_to_seconds`] / [`timespec_to_double`] для всех трёх
//!   C-вариантов (`TIMER_WIN32`/`TIMER_SDL`/`TIMER_LINUX`);
//! - [`Sys_Sleep`] — настоящий `thread::sleep`, кап 1000 мс как в C;
//! - командная строка: [`CommandLine`] с `Sys_CheckParm`,
//!   `_Sys_GetParmFromCmdLine`, `Sys_ParseCommandLine`, `Sys_MergeCommandLine`
//!   (глобальный `host.argv/argc/change_game` заменён явным состоянием);
//! - [`parse_tracer_pid`] / [`Sys_DebuggerPresent`] — разбор `/proc/self/status`
//!   (на Linux читается по-настоящему через `std::fs`);
//! - [`Sys_FindExecutable`] — поиск по `PATH` (чистое ядро
//!   [`find_executable_in_path`] с предикатом исполняемости);
//! - [`sys_strerror`] — локальная таблица glibc-строк (частичная, см. NEEDS);
//! - clipboard/shell/динамическая загрузка библиотек/печать/логи/ошибки —
//!   оркестрация перенесена точно, платформенные вызовы вынесены в трейты
//!   [`SysHooks`], [`MessagePump`], [`Clipboard`], [`ShellOpener`],
//!   [`DynamicLoader`], [`SysConsolePlatform`].
//!
//! REALIZATION (Linux, без внешних крейтов): дефолты трейтов и свободные
//! функции — настоящие Linux/POSIX реализации (`clock_gettime`,
//! `strerror_r`, `getpwuid(geteuid())`, `dlopen`/`dlsym`/`dlclose`,
//! fork+exec-аналог `xdg-open` через `Command`, `poll`+`read` для ввода,
//! `sigaction` для crash handler, `sys_con.c`-лог в stdout/файл), плюс
//! конфигурируемые конкретные типы [`LinuxPlatform`], [`PosixDynamicLoader`],
//! [`LinuxShellOpener`], [`SubprocessClipboard`], [`NullClipboard`],
//! [`LinuxMessagePump`]. Свободные `Wcon_*` на Linux — no-op/`NULL`:
//! весь `con_win.c` под `#ifdef XASH_W32CON`, окна нет никогда, а
//! `Wcon_Init` пуст и в исходном Win32-коде.

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::ffi::{CStr, CString};
use std::io::Write;
use std::os::raw::{c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

// =====================================================================
// Базовые типы (integrator: dedup)
// =====================================================================

/// integrator: dedup — C: `typedef unsigned char byte;` (`xash3d_types.h`)
pub type byte = u8;

/// integrator: dedup — C: `typedef long long longtime_t;` (`xash3d_types.h`,
/// через `integer64`)
pub type longtime_t = i64;

/// integrator: dedup — C: `typedef enum { false, true } qboolean;`
/// (`xash3d_types.h`); 4 байта, не `bool`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum qboolean {
    #[default]
    False = 0,
    True = 1,
}

impl From<bool> for qboolean {
    fn from(b: bool) -> Self {
        if b {
            qboolean::True
        } else {
            qboolean::False
        }
    }
}

impl From<qboolean> for bool {
    fn from(q: qboolean) -> Self {
        q == qboolean::True
    }
}

/// integrator: dedup — C: `#define MAX_STRING 256` (`common.h`)
pub const MAX_STRING: usize = 256;

/// integrator: dedup — C: `typedef char string[MAX_STRING];` (`common.h`)
pub type string = [c_char; MAX_STRING];

/// integrator: dedup — C: `#define MAX_SYSPATH PATH_MAX` (`common.h`);
/// на Linux `PATH_MAX == 4096`.
pub const MAX_SYSPATH: usize = 4096;

// =====================================================================
// Константы из чужих заголовков (integrator: dedup)
// =====================================================================

/// integrator: dedup — C: `#define TIMER_SDL 1` (`common/backends.h`)
pub const TIMER_SDL: c_int = 1;
/// integrator: dedup — C: `#define TIMER_LINUX 2` (`common/backends.h`)
pub const TIMER_LINUX: c_int = 2;
/// integrator: dedup — C: `#define TIMER_WIN32 3` (`common/backends.h`)
pub const TIMER_WIN32: c_int = 3;

/// integrator: dedup — C: `enum { D_INFO = 1, D_WARN, D_ERROR, D_AICONSOLE,
/// D_NOTE }` (`common.h:142-149`)
pub const D_INFO: c_int = 1;
/// integrator: dedup — см. [`D_INFO`]
pub const D_WARN: c_int = 2;
/// integrator: dedup — см. [`D_INFO`]
pub const D_ERROR: c_int = 3;
/// integrator: dedup — см. [`D_INFO`]
pub const D_AICONSOLE: c_int = 4;
/// integrator: dedup — см. [`D_INFO`]
pub const D_NOTE: c_int = 5;

/// integrator: dedup — C: анонимный enum `host_state` (`common.h:305-315`)
pub type host_state = c_int;
/// integrator: dedup — см. [`host_state`]
pub const HOST_INIT: host_state = 0;
/// integrator: dedup — см. [`host_state`]
pub const HOST_FRAME: host_state = 1;
/// integrator: dedup — см. [`host_state`]
pub const HOST_SHUTDOWN: host_state = 2;
/// integrator: dedup — см. [`host_state`]
pub const HOST_ERR_FATAL: host_state = 3;
/// integrator: dedup — см. [`host_state`]
pub const HOST_SLEEP: host_state = 4;
/// integrator: dedup — см. [`host_state`]
pub const HOST_NOFOCUS: host_state = 5;
/// integrator: dedup — см. [`host_state`]
pub const HOST_RESTART: host_state = 6;
/// integrator: dedup — см. [`host_state`]
pub const HOST_CRASHED: host_state = 7;

/// integrator: dedup — C: `#define GENERIC_UPDATE_PAGE "GenericUpdatePage"`
/// (`menu_int.h:202`)
pub const GENERIC_UPDATE_PAGE: &str = "GenericUpdatePage";
/// integrator: dedup — C: `#define PLATFORM_UPDATE_PAGE "PlatformUpdatePage"`
/// (`menu_int.h:201`)
pub const PLATFORM_UPDATE_PAGE: &str = "PlatformUpdatePage";
/// integrator: dedup — C: `#define XASH_UPDATE_PAGE
/// "https://github.com/FWGS/xash3d/releases/latest"` (`common.h:176`)
pub const XASH_UPDATE_PAGE: &str = "https://github.com/FWGS/xash3d/releases/latest";

/// C: `#define OPEN_COMMAND "open"` — только macOS (`common/port.h:49`)
#[cfg(target_os = "macos")]
pub const OPEN_COMMAND: &str = "open";
/// C: `#define OPEN_COMMAND "/bin/open"` — только Haiku (`common/port.h:53`)
#[cfg(target_os = "haiku")]
pub const OPEN_COMMAND: &str = "/bin/open";
/// C: `#define OPEN_COMMAND "xdg-open"` — прочие POSIX (`common/port.h:56`);
/// на Windows значения у макроса нет, здесь фолбэк для не-Unix таргетов.
#[cfg(not(any(target_os = "macos", target_os = "haiku")))]
pub const OPEN_COMMAND: &str = "xdg-open";

/// C: `#define BORDER1 "======================================\n"`
/// (`system.h:52`) — 38 знаков `=` и перевод строки.
pub const BORDER1: &str = "======================================\n";

// =====================================================================
// Глобальное состояние из system.c
// =====================================================================

/// C: `qboolean error_on_exit = false;` (`system.c:44`) — аргумент `exit()`
/// в [`Sys_Quit`].
pub static ERROR_ON_EXIT: AtomicBool = AtomicBool::new(false);

/// Текущее значение глобали `error_on_exit`.
pub fn error_on_exit() -> bool {
    ERROR_ON_EXIT.load(Ordering::SeqCst)
}

/// Установить глобаль `error_on_exit` (C присваивает напрямую).
pub fn set_error_on_exit(value: bool) {
    ERROR_ON_EXIT.store(value, Ordering::SeqCst);
}

// =====================================================================
// Время: Sys_DoubleTime / Sys_Sleep
// =====================================================================

/// Чистое ядро вариантов `TIMER_WIN32`/`TIMER_SDL`:
/// `(current - start) / frequency` (`system.c:70,87`).
/// При `frequency == 0` деление на ноль даёт `inf`/`NaN`, как в C с `double`.
pub fn perf_counter_to_seconds(current: longtime_t, start: longtime_t, frequency: longtime_t) -> f64 {
    (current - start) as f64 / frequency as f64
}

/// Чистое ядро варианта `TIMER_LINUX`:
/// `(double)ts.tv_sec + (double)ts.tv_nsec / 1000000000.0` (`system.c:105`).
/// Отличие от SDL/Win32: это абсолютное монотонное время, не с начала отсчёта
/// счётчика.
pub fn timespec_to_double(sec: i64, nsec: i64) -> f64 {
    sec as f64 + nsec as f64 / 1_000_000_000.0
}

static CLOCK_START: OnceLock<Instant> = OnceLock::new();

/// REALIZATION (Linux): `struct timespec` для `clock_gettime` (`system.c:96-105`).
#[cfg(target_os = "linux")]
#[repr(C)]
struct TimespecRt {
    tv_sec: i64,
    tv_nsec: i64,
}

#[cfg(target_os = "linux")]
extern "C" {
    fn clock_gettime(clk_id: c_int, ts: *mut TimespecRt) -> c_int;
}

/// `CLOCK_MONOTONIC` на Linux (`time.h`).
#[cfg(target_os = "linux")]
pub const SYS_CLOCK_MONOTONIC: c_int = 1;

/// C: `double Sys_DoubleTime(void)` (`system.c:54-107`, три варианта по
/// `XASH_TIMER`). REALIZATION: на Linux — буквально вариант `TIMER_LINUX`:
/// абсолютное монотонное время `clock_gettime(CLOCK_MONOTONIC)`
/// (`tv_sec + tv_nsec/1e9`, см. [`timespec_to_double`]; разности между
/// вызовами — как в C, абсолютный сдвиг на движку не виден). На прочих
/// платформах — `std::time::Instant` с первого вызова (семантика
/// вариантов SDL/Win32).
pub fn Sys_DoubleTime() -> f64 {
    #[cfg(target_os = "linux")]
    {
        let mut ts = TimespecRt { tv_sec: 0, tv_nsec: 0 };
        if unsafe { clock_gettime(SYS_CLOCK_MONOTONIC, &mut ts) } == 0 {
            return timespec_to_double(ts.tv_sec, ts.tv_nsec);
        }
    }
    CLOCK_START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// Кап из `Sys_Sleep`: `msec = min(msec, 1000)` (`system.c:274`, макрос `min`
/// из `mathlib.h`); `0` обрабатывается отдельно ранним выходом.
pub fn sys_sleep_clamped_ms(msec: u32) -> u32 {
    msec.min(1000)
}

/// C: `void Sys_Sleep(unsigned int msec)` (`system.c:269-282`).
/// Реальная реализация на `std::thread::sleep` (вместо `SDL_Delay`/`Sleep`/
/// `usleep`); `0` — ранний выход, иначе кап 1000 мс ([`sys_sleep_clamped_ms`]).
pub fn Sys_Sleep(msec: u32) {
    if msec == 0 {
        return;
    }
    std::thread::sleep(Duration::from_millis(sys_sleep_clamped_ms(msec) as u64));
}

// =====================================================================
// Ошибки: libc strerror_r (Unix) + локальная таблица как фолбэк
// =====================================================================

// GNU `strerror_r` (glibc, `_GNU_SOURCE` как в `system.c:15`): возвращает
// `char *` — указатель либо на буфер, либо на статическую строку.
#[cfg(unix)]
extern "C" {
    fn strerror_r(errnum: c_int, buf: *mut c_char, buflen: usize) -> *mut c_char;
}

/// REALIZATION: на Unix — настоящий libc `strerror_r` (полная таблица
/// платформы, включая `"Unknown error %d"` от glibc для неизвестных кодов);
/// на прочих платформах — локальная таблица [`sys_strerror_table_fallback`].
pub fn sys_strerror(errnum: c_int) -> String {
    #[cfg(unix)]
    {
        let mut buf = [0u8; 256];
        let ptr = unsafe {
            strerror_r(errnum, buf.as_mut_ptr() as *mut c_char, buf.len())
        };
        if !ptr.is_null() {
            return unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned();
        }
    }
    sys_strerror_table_fallback(errnum)
}

/// Локальная таблица текстов `strerror` (glibc, Linux) для частых `errno` —
/// фолбэк там, где нет libc `strerror_r`, и для чистых тестов таблицы.
pub fn sys_strerror_table_fallback(errnum: c_int) -> String {
    let text: Option<&str> = match errnum {
        0 => Some("Success"),
        1 => Some("Operation not permitted"),
        2 => Some("No such file or directory"),
        3 => Some("No such process"),
        4 => Some("Interrupted system call"),
        5 => Some("Input/output error"),
        6 => Some("No such device or address"),
        9 => Some("Bad file descriptor"),
        11 => Some("Resource temporarily unavailable"),
        12 => Some("Cannot allocate memory"),
        13 => Some("Permission denied"),
        14 => Some("Bad address"),
        17 => Some("File exists"),
        18 => Some("Invalid cross-device link"),
        20 => Some("Not a directory"),
        21 => Some("Is a directory"),
        22 => Some("Invalid argument"),
        24 => Some("Too many open files"),
        26 => Some("Text file busy"),
        27 => Some("File too large"),
        28 => Some("No space left on device"),
        29 => Some("Illegal seek"),
        30 => Some("Read-only file system"),
        32 => Some("Broken pipe"),
        36 => Some("File name too long"),
        39 => Some("Directory not empty"),
        40 => Some("Too many levels of symbolic links"),
        104 => Some("Connection reset by peer"),
        110 => Some("Connection timed out"),
        111 => Some("Connection refused"),
        _ => None,
    };
    match text {
        Some(s) => s.to_string(),
        None => format!("Unknown error {errnum}"),
    }
}

/// Текст ошибки для `std::io::Error`: `errno` через [`sys_strerror`], если
/// есть ОС-код, иначе `Display` самой ошибки (обёртка над таблицей выше).
pub fn sys_strerror_from_io_error(err: &std::io::Error) -> String {
    match err.raw_os_error() {
        Some(code) => sys_strerror(code),
        None => err.to_string(),
    }
}

// =====================================================================
// Командная строка
// =====================================================================

/// C: `const char *blank = "censored";` (`system.c:426,457`).
pub const CENSORED: &str = "censored";

/// Параметры, затираемые в `Sys_ParseCommandLine` при `change_game`
/// (`system.c:437-445`, сравнение `Q_stricmp` — без учёта регистра).
pub const PARSE_CENSORED_PARAMS: [&str; 5] = ["-game", "+game", "+map", "+load", "+changelevel"];

/// Состояние командной строки: замена глобалок `host.argc/host.argv/host.change_game`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommandLine {
    pub argv: Vec<String>,
    pub change_game: bool,
}

impl CommandLine {
    pub fn new(argv: Vec<String>, change_game: bool) -> Self {
        CommandLine { argv, change_game }
    }

    /// C: `host.argc`.
    pub fn argc(&self) -> c_int {
        self.argv.len() as c_int
    }

    /// C: `int Sys_CheckParm(const char *parm)` (`system.c:478-489`):
    /// позиция (1..argc-1) первого совпадения без учёта регистра, 0 — нет.
    /// `argv[0]` не ищется (цикл с `i = 1`).
    pub fn Sys_CheckParm(&self, parm: &str) -> c_int {
        for (i, arg) in self.argv.iter().enumerate().skip(1) {
            if arg.eq_ignore_ascii_case(parm) {
                return i as c_int;
            }
        }
        0
    }

    /// C: `qboolean _Sys_GetParmFromCmdLine(char *parm, char *out, size_t size)`
    /// (`system.c:498-512`). Значения `false` — тот же порядок проверок:
    /// нет параметра; параметра нет следующего значения (`argv[argc+1]`
    /// отсутствует — в C это NULL-терминатор за последним аргументом, из-за
    /// чего ветка `argc + 1 == host.argc` с пустой строкой недостижима при
    /// обычном argv; здесь сохранено наблюдаемое поведение).
    pub fn _Sys_GetParmFromCmdLine(&self, parm: &str) -> Option<String> {
        let idx = self.Sys_CheckParm(parm);
        if idx == 0 {
            return None;
        }
        let idx = idx as usize;
        if idx >= self.argv.len() {
            return None;
        }
        self.argv.get(idx + 1).cloned()
    }

    /// C-буферная форма `_Sys_GetParmFromCmdLine(..., out, size)`
    /// (макрос `Sys_GetParmFromCmdLine(parm, out)` в `system.h:102` передаёт
    /// `sizeof(out)`). Копирует как `Q_strncpy`: не длиннее `size - 1`,
    /// завершает нулём. При `false` буфер не трогается, как в C.
    ///
    /// # Safety
    /// `out` должен быть валиден для записи `size` байт или быть null
    /// (тогда возвращается `false`).
    pub unsafe fn Sys_GetParmFromCmdLineBuf(&self, parm: &str, out: *mut c_char, size: usize) -> qboolean {
        if out.is_null() || size == 0 {
            return qboolean::False;
        }
        match self._Sys_GetParmFromCmdLine(parm) {
            Some(value) => {
                let buf = std::slice::from_raw_parts_mut(out as *mut u8, size);
                let bytes = value.as_bytes();
                let n = bytes.len().min(size - 1);
                buf[..n].copy_from_slice(&bytes[..n]);
                buf[n] = 0;
                qboolean::True
            }
            None => qboolean::False,
        }
    }

    /// C: `void Sys_ParseCommandLine(int argc, const char **argv)`
    /// (`system.c:424-447`): запоминает argv; при `change_game` затирает
    /// [`PARSE_CENSORED_PARAMS`] в `"censored"` (цикл в C идёт с `i = 0`,
    /// включая `argv[0]` — сохранено).
    pub fn Sys_ParseCommandLine(&mut self) {
        if !self.change_game {
            return;
        }
        for arg in self.argv.iter_mut() {
            if PARSE_CENSORED_PARAMS.iter().any(|p| arg.eq_ignore_ascii_case(p)) {
                *arg = CENSORED.to_string();
            }
        }
    }

    /// C: `void Sys_MergeCommandLine()` (`system.c:455-468`): при
    /// `change_game` и dedicated затирает аргументы с префиксом `+menu_`
    /// (`Q_strnicmp(..., 6)`, без учёта регистра).
    pub fn Sys_MergeCommandLine(&mut self, dedicated: bool) {
        if !self.change_game {
            return;
        }
        for arg in self.argv.iter_mut() {
            if dedicated
                && arg.get(..6).map_or(false, |prefix| prefix.eq_ignore_ascii_case("+menu_"))
            {
                *arg = CENSORED.to_string();
            }
        }
    }
}

// =====================================================================
// Отладчик: разбор /proc/self/status
// =====================================================================

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Чистое ядро `Sys_DebuggerPresent` (`system.c:113-141`): ищет `"TracerPid:"`,
/// пропускает нецифры до первой цифры или `\n` (если встретился `\n` —
/// `false`), затем `Q_atoi` от остатка строки; ненулевой pid — `true`.
/// (В C выход за конец буфера при отсутствии цифры — UB; здесь `false`.)
pub fn parse_tracer_pid(status: &str) -> bool {
    let bytes = status.as_bytes();
    const NEEDLE: &[u8] = b"TracerPid:";
    let Some(mut i) = find_subslice(bytes, NEEDLE) else {
        return false;
    };
    i += NEEDLE.len();
    while i < bytes.len() && !(b'0'..=b'9').contains(&bytes[i]) {
        if bytes[i] == b'\n' {
            return false;
        }
        i += 1;
    }
    if i >= bytes.len() {
        return false;
    }
    let mut value: i64 = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        value = value.saturating_mul(10).saturating_add((bytes[i] - b'0') as i64);
        i += 1;
    }
    value != 0
}

/// C: `qboolean Sys_DebuggerPresent(void)` (`system.c:113`, только
/// Linux/BSD + `GDB_BREAK`): читает `/proc/self/status` (первые 1023 байта
/// в C; здесь целиком — на результат не влияет, `TracerPid` в начале файла
/// не бывает; отсутствие файла — `false`).
pub fn Sys_DebuggerPresent() -> bool {
    match std::fs::read_to_string("/proc/self/status") {
        Ok(status) => parse_tracer_pid(&status),
        Err(_) => false,
    }
}

// =====================================================================
// Sys_GetCurrentUser
// =====================================================================

/// Чистое ядро: окружение `USER`, затем `LOGNAME`, иначе `"Player"`
/// (фолбэк C-версии при отсутствии `pw_name`). Пустая строка не считается.
pub fn sys_get_current_user_from(get: impl Fn(&str) -> Option<String>) -> String {
    for key in ["USER", "LOGNAME"] {
        if let Some(value) = get(key) {
            if !value.is_empty() {
                return value;
            }
        }
    }
    "Player".to_string()
}

/// REALIZATION (POSIX): `pw_name` из `getpwuid(geteuid())` — первое поле
/// `struct passwd` по POSIX, поэтому читается прямым указателем без
/// описания всей структуры. `None` — pw нет или `pw_name` пуст (как
/// проверка `if (pw)` в C плюс защита от null-строки).
#[cfg(unix)]
fn sys_current_user_from_pw() -> Option<String> {
    extern "C" {
        fn geteuid() -> u32;
        fn getpwuid(uid: u32) -> *mut c_void;
    }
    unsafe {
        let pw = getpwuid(geteuid());
        if pw.is_null() {
            return None;
        }
        let name_ptr = *(pw as *const *const c_char);
        if name_ptr.is_null() {
            return None;
        }
        let name = CStr::from_ptr(name_ptr).to_string_lossy().into_owned();
        if name.is_empty() {
            None
        } else {
            Some(name)
        }
    }
}

/// C: `char *Sys_GetCurrentUser(void)` (`system.c:291-311`): на POSIX —
/// `getpwuid(geteuid())->pw_name`, иначе `"Player"`. REALIZATION: на Unix
/// сначала настоящий `getpwuid` (неподделываемо через env); если записи
/// нет — то же ядро [`sys_get_current_user_from`] (`USER`→`LOGNAME`→
/// `"Player"`), на не-Unix — только оно.
pub fn Sys_GetCurrentUser() -> String {
    #[cfg(unix)]
    if let Some(user) = sys_current_user_from_pw() {
        return user;
    }
    sys_get_current_user_from(|k| std::env::var(k).ok())
}

// =====================================================================
// Sys_FindExecutable
// =====================================================================

/// Чистое ядро `Sys_FindExecutable` (`system.c:314-358`): перебор сегментов
/// `PATH` через `:`, пустые сегменты пропускаются; кандидат собирается с
/// завершающим `/` при необходимости и принимается, только если
/// `length + baseLength + needTrailingSlash < buf_size` (строго, как в C) и
/// предикат `exists` (аналог `access(X_OK)`) истинен.
///
/// Отклонение: в C буфер на выходе при неудаче содержит последний
/// испробованный кандидат; здесь неудача — `None`.
pub fn find_executable_in_path(
    base_name: &str,
    path_env: Option<&str>,
    buf_size: usize,
    exists: impl Fn(&str) -> bool,
) -> Option<String> {
    if base_name.is_empty() {
        return None;
    }
    let env_path = path_env?;
    let base_len = base_name.len();
    for part in env_path.split(':') {
        let length = part.len();
        if length == 0 {
            continue;
        }
        let need_trailing_slash = if part.ends_with('/') { 0 } else { 1 };
        if length + base_len + need_trailing_slash < buf_size {
            let candidate = if need_trailing_slash == 1 {
                format!("{part}/{base_name}")
            } else {
                format!("{part}{base_name}")
            };
            if exists(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

/// Проверка «исполняемый файл» без libc: на Unix — файл с любым битом `x`
/// (`access(X_OK)` грубо эквивалентен; не учитывает ACL/ACL-маски и root),
/// иначе просто «файл существует».
fn is_executable_file(path: &str) -> bool {
    match std::fs::metadata(path) {
        Ok(md) => {
            if !md.is_file() {
                return false;
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                md.permissions().mode() & 0o111 != 0
            }
            #[cfg(not(unix))]
            {
                true
            }
        }
        Err(_) => false,
    }
}

/// C: `qboolean Sys_FindExecutable(const char *baseName, char *buf, size_t size)`
/// (`system.c:314`): настоящий поиск по окружению `PATH`.
pub fn Sys_FindExecutable(base_name: &str, buf_size: usize) -> Option<String> {
    let path = std::env::var("PATH").ok();
    find_executable_in_path(base_name, path.as_deref(), buf_size, is_executable_file)
}

/// C-буферная форма `Sys_FindExecutable(baseName, buf, size)`:
/// при успехе пишет найденный путь в `buf` (с нулём), при неудаче буфер
/// не трогает (в C там остаётся последний кандидат — отклонение).
///
/// # Safety
/// `out` должен быть валиден для записи `size` байт или быть null
/// (тогда `false`).
pub unsafe fn Sys_FindExecutableBuf(base_name: &str, out: *mut c_char, size: usize) -> qboolean {
    if out.is_null() || size == 0 {
        return qboolean::False;
    }
    match Sys_FindExecutable(base_name, size) {
        Some(found) => {
            let buf = std::slice::from_raw_parts_mut(out as *mut u8, size);
            let bytes = found.as_bytes();
            let n = bytes.len().min(size - 1);
            buf[..n].copy_from_slice(&bytes[..n]);
            buf[n] = 0;
            qboolean::True
        }
        None => qboolean::False,
    }
}

// =====================================================================
// Обрезка в стиле Q_snprintf/Q_strncpy
// =====================================================================

/// Обрезка как после `Q_snprintf(buf, size, ...)` / `Q_strncpy(..., size)`:
/// не длиннее `size - 1` байт, на границе символа.
pub fn truncate_q_snprintf(s: &str, size: usize) -> String {
    if size == 0 {
        return String::new();
    }
    let max = size - 1;
    if s.len() <= max {
        return s.to_string();
    }
    let mut cut = max;
    while cut > 0 && !s.is_char_boundary(cut) {
        cut -= 1;
    }
    s[..cut].to_string()
}

// =====================================================================
// Трейт платформенных хуков печати/ошибок (SysHooks)
// =====================================================================

/// Платформенные действия, нужные оркестрации `Sys_Print`/`Msg`/`MsgDev`/
/// `Sys_Warn`/`Sys_Error`/`Sys_Break`/`Sys_Quit` и загрузчику библиотек.
/// REALIZATION: дефолты — настоящая standalone-Linux семантика C:
/// `sys_print_log` — `sys_con.c` в stdout/лог-файл (глобальный
/// [`LinuxPlatform`]), `show_message_box` — stderr-ветка `MSGBOX`
/// (`system.h:51-55`), `debugger_break` — `DEBUG_BREAK` (`int3`/
/// `raise(SIGINT)` только если трейсится), `wait_for_quit` — пустая
/// не-Win32 ветка [`Sys_WaitForQuit`]. Остальные дефолты — no-op там, где
/// в C за действием стоит отсутствующий в standalone код движка
/// (GUI-консоль `Con_Print`, rcon-редирект без цели, SDL-окно,
/// `SV_SysError`/`Host_Shutdown`) или Win32-only `Wcon_*`.
pub trait SysHooks {
    /// `Con_Print(pMsg)`: клиентская GUI-консоль (`client/console.c`) —
    /// в stdout не печатает; dedicated-вариант в C пуст (`dedicated.c:135`).
    fn con_print(&self, _msg: &[u8]) {}
    /// `Sys_PrintLog(pMsg)` (`sys_con.c`): stdout с таймстампом + лог-файл.
    fn sys_print_log(&self, msg: &[u8]) {
        global_platform().print_log_inner(msg);
    }
    /// `Rcon_Print(pMsg)`: без rcon-цели пуста (`sv_client.c:611`).
    fn rcon_print(&self, _msg: &[u8]) {}
    /// `Wcon_Print(buffer)`: только Win32 (`XASH_W32CON`).
    fn wcon_print(&self, _msg: &[u8]) {}
    /// `Wcon_ShowConsole(show)`: только Win32.
    fn wcon_show_console(&self, _show: bool) {}
    /// `Wcon_DisableInput()`: только Win32.
    fn wcon_disable_input(&self) {}
    /// `MSGBOX*` без SDL/Android/Win32: stderr
    /// `BORDER1 "<title>: %s\n" BORDER1` (`system.h:52-55`).
    fn show_message_box(&self, title: &str, text: &str) {
        let _ = write!(std::io::stderr(), "{BORDER1}{title}: {text}\n{BORDER1}");
        let _ = std::io::stderr().flush();
    }
    /// SDL: `SDL_HideWindow(host.hWnd)` перед показом ошибки; без окна — пусто.
    fn hide_window(&self) {}
    /// `SV_SysError(text)`: серверная часть движка (вне батча) — no-op,
    /// интегратору переопределить.
    fn sv_sys_error(&self, _text: &str) {}
    /// `Host_Shutdown()`: движок (вне батча) — no-op, интегратору переопределить.
    fn host_shutdown(&self) {}
    /// Ожидание `WM_QUIT`: на не-Win32 `Sys_WaitForQuit` пуста (`system.c:619-641`).
    fn wait_for_quit(&self) {}
    /// Макрос `DEBUG_BREAK` (`system.c:143-152`): только если процесс
    /// трейсится ([`Sys_DebuggerPresent`]) — `int3` на x86/x86_64,
    /// `raise(SIGINT)` на прочем Unix; на не-Unix и не-x86 — нейтральный
    /// no-op (Win32-ветка `DEBUG_BREAK` вне батча).
    fn debugger_break(&self) {
        sys_debugger_break();
    }
    /// Сон через [`Sys_Sleep`] (реальная реализация по умолчанию).
    fn sleep_ms(&self, msec: u32) {
        Sys_Sleep(msec);
    }
    /// `exit(code)` — реальная реализация по умолчанию.
    fn exit_process(&self, code: c_int) -> ! {
        std::process::exit(code)
    }
}

/// Минимальное состояние хоста, нужное `system.c` (поля глобального `host`):
/// только то, что читает/пишет эта пара файлов. `w32con` — рантайм-флаг
/// ветки `XASH_W32CON` (в C это compile-time).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysHostState {
    pub state: host_state,
    pub developer: c_int,
    pub change_game: bool,
    pub crashed: bool,
    pub dedicated: bool,
    pub w32con: bool,
}

impl Default for SysHostState {
    fn default() -> Self {
        SysHostState {
            state: HOST_FRAME,
            developer: 0,
            change_game: false,
            crashed: false,
            dedicated: false,
            w32con: false,
        }
    }
}

// =====================================================================
// Печать: Sys_Print / Msg / MsgDev
// =====================================================================

/// Внутренний предел буфера `Sys_Print` ветки `XASH_W32CON` (`system.c:815`).
pub const SYS_PRINT_W32CON_BUFSIZE: usize = 32768;

/// Чистое ядро ветки `XASH_W32CON` в `Sys_Print` (`system.c:813-868`):
/// возвращает `(buffer, logbuf)`.
///
/// - если сообщение длиннее `32767` байт — берётся последний кусок в 32767
///   байт (`msg + len - sizeof(buffer) + 1`);
/// - `\n\r` → `buffer`: `\r\n`, `logbuf`: `\n` (плюс пропуск `\r`);
/// - `\r` → только `buffer`: `\r\n`;
/// - `\n` → `buffer`: `\r\n`, `logbuf`: `\n`;
/// - байты `'\35' '\36' '\37'` (восьмеричные, 29/30/31) пропускаются
///   (псевдографика консоли) — вместе со следующим символом: в C
///   `i++` внутри ветки плюс общий `i++` внизу цикла (сохранённый баг
///   оригинала, `system.c:849-852,862`);
/// - `IsColorString`: `^` с цифрой следом — пропускаются оба символа
///   тем же двойным `i++` (`system.c:853-856,862`), цифра не печатается;
/// - остальное копируется в оба буфера побайтно.
///
/// Граница цикла в C: `(b - buffer) < sizeof(buffer) - 1`; при записи `\r\n`
/// вплотную к границе C может выйти на 1 байт за буфер — здесь `Vec`, выход
/// за границу невозможен (отклонение только для этого UB-края).
pub fn sys_print_w32con_transform(msg: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let cap = SYS_PRINT_W32CON_BUFSIZE;
    let start = if msg.len() > cap - 1 {
        msg.len() - (cap - 1)
    } else {
        0
    };
    let s = &msg[start..];
    let mut buffer: Vec<u8> = Vec::new();
    let mut logbuf: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while i < s.len() && buffer.len() < cap - 1 {
        let c = s[i];
        if c == b'\n' && i + 1 < s.len() && s[i + 1] == b'\r' {
            buffer.extend_from_slice(b"\r\n");
            logbuf.push(b'\n');
            i += 1;
        } else if c == b'\r' {
            buffer.extend_from_slice(b"\r\n");
        } else if c == b'\n' {
            buffer.extend_from_slice(b"\r\n");
            logbuf.push(b'\n');
        } else if c == 29 || c == 30 || c == 31 {
            // '\35' '\36' '\37' — пропуск псевдографики консоли;
            // i += 1 здесь + i += 1 внизу = скип ещё и следующего символа (как в C)
            i += 1;
        } else if c == b'^' && i + 1 < s.len() && s[i + 1].is_ascii_digit() {
            // IsColorString: скип '^' и цифры (i += 1 здесь + i += 1 внизу, как в C)
            i += 1;
        } else {
            buffer.push(c);
            logbuf.push(c);
        }
        i += 1;
    }
    (buffer, logbuf)
}

fn sys_print_dispatch(hooks: &dyn SysHooks, dedicated: bool, w32con: bool, msg: &[u8]) {
    // C-строка: всё после первого NUL невидимо.
    let end = msg.iter().position(|&b| b == 0).unwrap_or(msg.len());
    let msg = &msg[..end];
    if !dedicated {
        hooks.con_print(msg);
    }
    if w32con {
        let (buffer, logbuf) = sys_print_w32con_transform(msg);
        hooks.sys_print_log(&logbuf);
        hooks.wcon_print(&buffer);
    } else {
        hooks.sys_print_log(msg);
    }
    hooks.rcon_print(msg);
}

/// C: `void Sys_Print(const char *pMsg)` (`system.c:806-874`).
/// Порядок: `Con_Print` (если не dedicated) → `Sys_PrintLog` (+ `Wcon_Print`
/// с преобразованным буфером в ветке `XASH_W32CON`) → `Rcon_Print`.
/// Параметры `dedicated`/`w32con` — рантайм-аналоги `Host_IsDedicated()` и
/// compile-time `XASH_W32CON`.
pub fn Sys_Print(hooks: &dyn SysHooks, dedicated: bool, w32con: bool, msg: &[u8]) {
    sys_print_dispatch(hooks, dedicated, w32con, msg);
}

/// C: буфер текста `Sys_Error`: `char text[4096]` (`system.c:676`).
pub const SYS_ERROR_TEXT_SIZE: usize = 4096;
/// C: буфер `Msg`/`MsgDev`: `char text[8192]` (`system.c:886,905`).
pub const SYS_MSG_TEXT_SIZE: usize = 8192;

/// C: `void Msg(const char *pMsg, ...)` (`system.c:883-893`): форматирование
/// (здесь аргумент уже строка) с обрезкой до 8191 символа → [`Sys_Print`].
pub fn Msg(hooks: &dyn SysHooks, dedicated: bool, w32con: bool, text: &str) {
    let truncated = truncate_q_snprintf(text, SYS_MSG_TEXT_SIZE);
    sys_print_dispatch(hooks, dedicated, w32con, truncated.as_bytes());
}

/// Чистое ядро `MsgDev`: гейт `developer < level` и префиксы
/// (`system.c:907-926`):
/// `D_WARN` → `"^3Warning:^7 %s"`, `D_ERROR` → `"^1Error:^7 %s"`,
/// `D_INFO`/`D_NOTE`/`D_AICONSOLE` → как есть, прочие уровни — ничего
/// (в C `switch` без `default`).
pub fn msg_dev_format(developer: c_int, level: c_int, text: &str) -> Option<String> {
    if developer < level {
        return None;
    }
    match level {
        D_WARN => Some(format!("^3Warning:^7 {text}")),
        D_ERROR => Some(format!("^1Error:^7 {text}")),
        D_INFO | D_NOTE | D_AICONSOLE => Some(text.to_string()),
        _ => None,
    }
}

/// C: `void MsgDev(int level, const char *pMsg, ...)` (`system.c:902-927`):
/// обрезка до 8191 символа → [`msg_dev_format`] → [`Sys_Print`].
pub fn MsgDev(hooks: &dyn SysHooks, developer: c_int, dedicated: bool, w32con: bool, level: c_int, text: &str) {
    let truncated = truncate_q_snprintf(text, SYS_MSG_TEXT_SIZE);
    if let Some(formatted) = msg_dev_format(developer, level, &truncated) {
        sys_print_dispatch(hooks, dedicated, w32con, formatted.as_bytes());
    }
}

/// C: `MSGBOX`/`MSGBOX2`/`MSGBOX3` (`system.h:40-56`): заголовки диалогов.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsgBoxKind {
    /// `MSGBOX`: "Xash Error"
    Xash,
    /// `MSGBOX2`: "Host Error"
    Host,
    /// `MSGBOX3`: "Host Recursive Error"
    HostRecursive,
}

impl MsgBoxKind {
    /// Заголовок окна (варианты SDL_messagebox/Win32 MessageBox/Android).
    pub fn title(&self) -> &'static str {
        match self {
            MsgBoxKind::Xash => "Xash Error",
            MsgBoxKind::Host => "Host Error",
            MsgBoxKind::HostRecursive => "Host Recursive Error",
        }
    }

    /// Текст stderr-варианта (все остальные платформы):
    /// `BORDER1 "Xash Error: %s\n" BORDER1` (`system.h:53-55`).
    pub fn format_stderr(&self, text: &str) -> String {
        format!("{BORDER1}{}: {text}\n{BORDER1}", self.title())
    }
}

/// C: `#define ASSERT(exp) if(!(exp)) Sys_Break("assert failed at %s:%i\n", __FILE__, __LINE__)`
/// (`system.h:61`) — только форматирование текста (вызывать должен код с
/// `file!()`/`line!()`).
pub fn sys_assert_failed_text(file: &str, line: c_int) -> String {
    format!("assert failed at {file}:{line}\n")
}

// =====================================================================
// Sys_Warn / Sys_Error / Sys_Break / Sys_Quit
// =====================================================================

/// C: `void Sys_Warn(const char *format, ...)` (`system.c:650-663`):
/// `DEBUG_BREAK` → обрезка текста до `MAX_SYSPATH` → `Msg("Sys_Warn: %s\n")`
/// → `MSGBOX`, если не dedicated (dedicated не должен висеть на диалоге).
pub fn Sys_Warn(host: &SysHostState, hooks: &dyn SysHooks, text: &str) {
    hooks.debugger_break();
    let truncated = truncate_q_snprintf(text, MAX_SYSPATH);
    let msg = format!("Sys_Warn: {truncated}\n");
    sys_print_dispatch(hooks, host.dedicated, host.w32con, msg.as_bytes());
    if !host.dedicated {
        hooks.show_message_box(MsgBoxKind::Xash.title(), &truncated);
    }
}

/// C: `void Sys_Error(const char *format, ...)` (`system.c:673-720`).
/// Порядок как в оригинале, включая баг: проверка
/// `host.developer > 0 || host.state != HOST_FRAME` идёт *после* присвоения
/// `host.state = HOST_ERR_FATAL`, поэтому условие всегда истинно и ветка
/// `else` недостижима — сохранено буквально.
pub fn Sys_Error(host: &mut SysHostState, hooks: &dyn SysHooks, text: &str) {
    hooks.debugger_break();
    if host.state == HOST_ERR_FATAL {
        return; // don't execute more than once
    }
    if host.change_game {
        hooks.sleep_ms(200);
    }
    set_error_on_exit(true);
    host.state = HOST_ERR_FATAL;
    let text = truncate_q_snprintf(text, SYS_ERROR_TEXT_SIZE);

    hooks.sv_sys_error(&text);

    if !host.dedicated {
        hooks.hide_window();
    }

    if host.developer > 0 || host.state != HOST_FRAME {
        if host.w32con {
            hooks.wcon_show_console(true);
            hooks.wcon_disable_input();
        }
        sys_print_dispatch(hooks, host.dedicated, host.w32con, text.as_bytes());
        hooks.show_message_box(MsgBoxKind::Xash.title(), &text);
        hooks.wait_for_quit();
    } else {
        if host.w32con {
            hooks.wcon_show_console(false);
        }
        hooks.show_message_box(MsgBoxKind::Xash.title(), &text);
    }

    Sys_Quit(host, hooks);
}

/// C: `void Sys_Break(const char *format, ...)` (`system.c:729-769`):
/// как [`Sys_Error`], но без `sleep`/`SV_SysError`, обрезка `MAX_SYSPATH` и
/// условие ветки `Host_IsDedicated() || host.developer > 0`.
pub fn Sys_Break(host: &mut SysHostState, hooks: &dyn SysHooks, text: &str) {
    hooks.debugger_break();
    if host.state == HOST_ERR_FATAL {
        return; // don't multiple executes
    }
    set_error_on_exit(true);
    host.state = HOST_ERR_FATAL;
    let text = truncate_q_snprintf(text, MAX_SYSPATH);

    if !host.dedicated {
        hooks.hide_window();
    }

    if host.dedicated || host.developer > 0 {
        if host.w32con {
            hooks.wcon_show_console(true);
            hooks.wcon_disable_input();
        }
        sys_print_dispatch(hooks, host.dedicated, host.w32con, text.as_bytes());
        hooks.show_message_box(MsgBoxKind::Xash.title(), &text);
        hooks.wait_for_quit();
    } else {
        if host.w32con {
            hooks.wcon_show_console(false);
        }
        hooks.show_message_box(MsgBoxKind::Xash.title(), &text);
    }

    Sys_Quit(host, hooks);
}

/// Код выхода `Sys_Quit` (`system.c:794-796`): `127` при `host.crashed`,
/// иначе `error_on_exit` как `int`.
pub fn sys_quit_exit_code(crashed: bool, error_on_exit: bool) -> c_int {
    if crashed {
        127
    } else if error_on_exit {
        1
    } else {
        0
    }
}

/// C: `void Sys_Quit(void)` (`system.c:790-797`): `MsgDev(D_INFO,
/// "Shutting down...\n")` → `Host_Shutdown()` → `exit(...)`.
/// `exit_process` обязан расходиться (`-> !`), как настоящий `exit`.
pub fn Sys_Quit(host: &SysHostState, hooks: &dyn SysHooks) {
    MsgDev(hooks, host.developer, host.dedicated, host.w32con, D_INFO, "Shutting down...\n");
    hooks.host_shutdown();
    hooks.exit_process(sys_quit_exit_code(host.crashed, error_on_exit()));
}

// =====================================================================
// Буфер обмена
// =====================================================================

/// Платформенный буфер обмена (SDL: `SDL_GetClipboardText`/
/// `SDL_SetClipboardText`, `system.c:230-260`). REALIZATION: дефолт —
/// буквально не-SDL ветка C (пустая строка и ничего не делать,
/// `system.c:235,257-259`); настоящий Linux-буфер — [`SubprocessClipboard`]
/// (Wayland/X11 утилиты) или [`NullClipboard`].
pub trait Clipboard {
    fn get_clipboard_text(&self) -> String {
        String::new()
    }
    fn set_clipboard_text(&self, _text: &str) {}
}

/// Не-SDL ветка C как отдельный тип: геттер пуст, сеттер ничего не делает.
#[derive(Debug, Clone, Copy, Default)]
pub struct NullClipboard;

impl Clipboard for NullClipboard {}

/// REALIZATION (Linux): буфер обмена внешними утилитами — Wayland
/// `wl-paste --no-newline`/`wl-copy`, иначе X11 `xclip`, иначе `xsel`.
/// Команды задаются явно (`get_cmd`/`set_cmd`: программа + аргументы;
/// сеттеру текст подаётся в stdin), поэтому тестируется фейковыми
/// командами без касания реального буфера пользователя.
#[derive(Debug, Clone)]
pub struct SubprocessClipboard {
    pub get_cmd: Vec<String>,
    pub set_cmd: Vec<String>,
}

impl Clipboard for SubprocessClipboard {
    fn get_clipboard_text(&self) -> String {
        let (Some(prog), Some(args)) = (self.get_cmd.first(), self.get_cmd.get(1..)) else {
            return String::new();
        };
        match std::process::Command::new(prog).args(args).output() {
            Ok(out) => String::from_utf8_lossy(&out.stdout).into_owned(),
            Err(_) => String::new(),
        }
    }

    fn set_clipboard_text(&self, text: &str) {
        let (Some(prog), Some(args)) = (self.set_cmd.first(), self.set_cmd.get(1..)) else {
            return;
        };
        let mut child = match std::process::Command::new(prog)
            .args(args)
            .stdin(std::process::Stdio::piped())
            .spawn()
        {
            Ok(c) => c,
            Err(_) => return,
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        let _ = child.wait();
    }
}

/// Подобрать настоящий Linux-буфер по окружению: Wayland (если задан
/// `WAYLAND_DISPLAY` и есть `wl-paste`/`wl-copy`), иначе `xclip`, иначе
/// `xsel`; `None` — ни одной утилиты нет (тогда [`NullClipboard`]).
pub fn linux_clipboard() -> Option<SubprocessClipboard> {
    let to_cmd = |parts: &[&str]| parts.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    let found = |name: &str| Sys_FindExecutable(name, MAX_SYSPATH).is_some();
    if std::env::var_os("WAYLAND_DISPLAY").is_some() && found("wl-paste") && found("wl-copy") {
        return Some(SubprocessClipboard {
            get_cmd: to_cmd(&["wl-paste", "--no-newline"]),
            set_cmd: to_cmd(&["wl-copy"]),
        });
    }
    if found("xclip") {
        return Some(SubprocessClipboard {
            get_cmd: to_cmd(&["xclip", "-selection", "clipboard", "-o"]),
            set_cmd: to_cmd(&["xclip", "-selection", "clipboard", "-i"]),
        });
    }
    if found("xsel") {
        return Some(SubprocessClipboard {
            get_cmd: to_cmd(&["xsel", "--clipboard", "--output"]),
            set_cmd: to_cmd(&["xsel", "--clipboard", "--input"]),
        });
    }
    None
}

/// C: статический буфер `Sys_GetClipboardData`: `static char data[1024]`
/// (`system.c:232`).
pub const SYS_CLIPBOARD_BUFSIZE: usize = 1024;

/// C: `char *Sys_GetClipboardData(void)` (`system.c:230-246`): без SDL
/// возвращает пустую строку; с SDL — содержимое буфера, обрезанное
/// `Q_strncpy` до 1023 символов. Здесь обрезка — на стороне оркестрации.
pub fn Sys_GetClipboardData(clip: &dyn Clipboard) -> String {
    truncate_q_snprintf(&clip.get_clipboard_text(), SYS_CLIPBOARD_BUFSIZE)
}

/// Текст для `SDL_SetClipboardText((char *)buffer)`: C-строка до первого
/// NUL (параметр `size` оригинал игнорирует, `system.c:258`).
pub fn clipboard_bytes_to_c_string(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// C: `void Sys_SetClipboardData(const byte *buffer, size_t size)`
/// (`system.c:255-260`); без SDL — ничего (но текст всё равно строится
/// по правилу C-строки).
pub fn Sys_SetClipboardData(clip: &dyn Clipboard, buffer: &[u8]) {
    let text = clipboard_bytes_to_c_string(buffer);
    clip.set_clipboard_text(&text);
}

// =====================================================================
// Sys_ShellExecute
// =====================================================================

/// Платформенное открытие пути (Win32 `ShellExecute`, Linux fork+exec
/// `xdg-open`, Android, Haiku `system()`). REALIZATION: дефолт на Linux —
/// [`LinuxShellOpener`] с [`OPEN_COMMAND`]; на не-Linux — нейтральный
/// no-op (Win32/Android/Haiku ветки `system.c:368-411` вне Linux —
/// реализация интегратору).
pub trait ShellOpener {
    fn open_path(&self, path: &str, parms: &str) {
        #[cfg(target_os = "linux")]
        {
            LinuxShellOpener::default().open_path(path, parms);
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (path, parms);
            // Не-Linux: нейтральный no-op; ShellExecute/Android/Haiku-ветки
            // `system.c:368-411` — интегратору (см. LinuxShellOpener на Linux).
        }
    }
}

/// REALIZATION (Linux, `system.c:379-396`): найти команду открытия
/// ([`OPEN_COMMAND`] = `xdg-open` на Linux) поиском по `PATH` с буфером
/// 128 как в C, и запустить её с путём — аналог `fork`+`execve(argv,
/// environ)`: родитель не ждёт ребёнка, окружение наследуется, `parms`
/// Linux-веткой игнорируется (как в C). Не нашлась утилита — то же
/// предупреждение, что `MsgDev(D_WARN, "Could not find xdg-open utility")`,
/// только в stderr (хуков у опенера нет).
#[derive(Debug, Clone)]
pub struct LinuxShellOpener {
    pub command: String,
}

impl Default for LinuxShellOpener {
    fn default() -> Self {
        LinuxShellOpener { command: OPEN_COMMAND.to_string() }
    }
}

impl ShellOpener for LinuxShellOpener {
    fn open_path(&self, path: &str, _parms: &str) {
        let path_env = std::env::var("PATH").ok();
        let found = find_executable_in_path(&self.command, path_env.as_deref(), 128, is_executable_file);
        match found {
            Some(prog) => {
                let _ = std::process::Command::new(&prog).arg(path).spawn();
            }
            None => {
                let _ = write!(std::io::stderr(), "Could not find {} utility\n", self.command);
            }
        }
    }
}

/// Нормализация `Sys_ShellExecute`: `GENERIC_UPDATE_PAGE`/
/// `PLATFORM_UPDATE_PAGE` → `XASH_UPDATE_PAGE` (`system.c:369-370,381-382`).
pub fn normalize_update_page(path: &str) -> &str {
    if path == GENERIC_UPDATE_PAGE || path == PLATFORM_UPDATE_PAGE {
        XASH_UPDATE_PAGE
    } else {
        path
    }
}

/// План Linux-ветки: найти [`OPEN_COMMAND`] в `PATH` (буфер `xdgOpen[128]`
/// в оригинале, `system.c:384-387`) и собрать `argv = {found, path}` для
/// fork+exec; `None` — утилита не найдена (в C тогда `MsgDev(D_WARN, ...)`).
pub fn sys_linux_open_plan(
    path: &str,
    path_env: Option<&str>,
    exists: impl Fn(&str) -> bool,
) -> Option<Vec<String>> {
    let found = find_executable_in_path(OPEN_COMMAND, path_env, 128, exists)?;
    Some(vec![found, normalize_update_page(path).to_string()])
}

/// Текст команды Haiku-ветки (`system.c:399-411`):
/// путь без префикса `http` получает `http://`, команда —
/// `"<OPEN_COMMAND> <path> &"` с обрезкой до `MAX_SYSPATH`.
pub fn haiku_shell_command(path: &str, open_command: &str) -> String {
    let with_scheme;
    let effective = if path.starts_with("http") {
        path
    } else {
        with_scheme = format!("http://{path}");
        &with_scheme
    };
    truncate_q_snprintf(&format!("{open_command} {effective} &"), MAX_SYSPATH)
}

/// C: `void Sys_ShellExecute(const char *path, const char *parms,
/// qboolean shouldExit)` (`system.c:366-416`): нормализация страницы
/// обновления → платформенное открытие → при `shouldExit` [`Sys_Quit`]
/// (здесь `quit` — замыкание, обычно обёртка над `Sys_Quit`).
pub fn Sys_ShellExecute(opener: &dyn ShellOpener, quit: &dyn Fn(), path: &str, parms: &str, should_exit: bool) {
    let normalized = normalize_update_page(path);
    opener.open_path(normalized, parms);
    if should_exit {
        quit();
    }
}

// =====================================================================
// Динамическая загрузка библиотек: dllfunc_t / dll_info_t
// =====================================================================

/// C: `typedef struct dllfunc_s { const char *name; void **func; } dllfunc_t;`
/// (`system.h:72-76`). Порядок и типы полей — как в C (структуру нельзя
/// менять: описания dll в коде пишут по смещениям, `system.h:63-70`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct dllfunc_s {
    pub name: *const c_char,
    pub func: *mut *mut c_void,
}

/// C: `dllfunc_t`
pub type dllfunc_t = dllfunc_s;

/// C: `typedef struct dll_info_s { const char *name; const dllfunc_t *fcts;
/// qboolean crash; void *link; } dll_info_t;` (`system.h:78-84`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct dll_info_s {
    pub name: *const c_char,
    pub fcts: *const dllfunc_t,
    pub crash: qboolean,
    pub link: *mut c_void,
}

/// C: `dll_info_t`
pub type dll_info_t = dll_info_s;

/// Платформенный загрузчик: POSIX `dlopen`/`dlsym`/`dlclose`, Win32
/// `LoadLibrary`/`GetProcAddress`/`FreeLibrary` (`system.c:554,589,606`;
/// POSIX-макросы — `port.h:108-111`). REALIZATION: на Unix дефолты —
/// настоящие libc-вызовы (см. [`posix_load_library`]); на не-Unix —
/// нейтральные NULL/no-op (Win32-ветка `LoadLibrary` — интегратору).
/// `NULL`-указатель — неуспех, как в C.
pub trait DynamicLoader {
    fn load_library(&self, name: &str) -> *mut c_void {
        posix_load_library(name)
    }
    fn get_proc_address(&self, handle: *mut c_void, name: &str) -> *mut c_void {
        posix_get_proc_address(handle, name)
    }
    fn free_library(&self, handle: *mut c_void) {
        posix_free_library(handle);
    }
}

/// Настоящий POSIX-загрузчик как отдельный тип (дефолты трейта — он же).
#[derive(Debug, Clone, Copy, Default)]
pub struct PosixDynamicLoader;

impl DynamicLoader for PosixDynamicLoader {}

/// `RTLD_NOW`: Linux/glibc/BSD — 2, macOS — 10 (`dlfcn.h`).
#[cfg(unix)]
const SYS_RTLD_NOW: c_int = if cfg!(target_os = "macos") { 10 } else { 2 };

/// REALIZATION: `dlopen(name, RTLD_NOW)` (`port.h:108`). Имя с внутренним
/// NUL или null-хэндл невозможны через `&str`/`CString` — неуспех = NULL.
pub fn posix_load_library(name: &str) -> *mut c_void {
    #[cfg(unix)]
    {
        extern "C" {
            fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
        }
        match CString::new(name) {
            Ok(c_name) => unsafe { dlopen(c_name.as_ptr(), SYS_RTLD_NOW) },
            Err(_) => std::ptr::null_mut(),
        }
    }
    #[cfg(not(unix))]
    {
        let _ = name;
        // Не-Unix: NULL = неуспех, как в C; Win32 `LoadLibrary` — интегратору.
        std::ptr::null_mut()
    }
}

/// REALIZATION: `dlsym(handle, name)` (`port.h:109`); null-хэндл — NULL.
pub fn posix_get_proc_address(handle: *mut c_void, name: &str) -> *mut c_void {
    #[cfg(unix)]
    {
        extern "C" {
            fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        }
        if handle.is_null() {
            return std::ptr::null_mut();
        }
        match CString::new(name) {
            Ok(c_name) => unsafe { dlsym(handle, c_name.as_ptr()) },
            Err(_) => std::ptr::null_mut(),
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (handle, name);
        // Не-Unix: NULL = неуспех; Win32 `GetProcAddress` — интегратору.
        std::ptr::null_mut()
    }
}

/// REALIZATION: `dlclose(handle)` (`port.h:111`); результат C игнорирует.
pub fn posix_free_library(handle: *mut c_void) {
    #[cfg(unix)]
    {
        extern "C" {
            fn dlclose(handle: *mut c_void) -> c_int;
        }
        if !handle.is_null() {
            unsafe {
                dlclose(handle);
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = handle;
        // Не-Unix: no-op; Win32 `FreeLibrary` — интегратору.
    }
}

/// Безопасный слот экспортируемой функции (аналог пары `name`/`*func`
/// из `dllfunc_t`, где `func` — значение указателя, а не `void **`).
#[derive(Debug, Clone)]
pub struct DllFunctionSlot {
    pub name: String,
    pub func: *mut c_void,
}

/// Безопасное описание библиотеки (аналог [`dll_info_t`] для оркестрации).
#[derive(Debug, Clone, Default)]
pub struct DllInfo {
    pub name: Option<String>,
    pub fcts: Vec<DllFunctionSlot>,
    pub crash: bool,
    pub link: *mut c_void,
}

fn dll_msg_dev(host: &SysHostState, hooks: &dyn SysHooks, level: c_int, text: &str) {
    MsgDev(hooks, host.developer, host.dedicated, host.w32con, level, text);
}

/// C: `qboolean Sys_LoadLibrary(dll_info_t *dll)` (`system.c:533-582`),
/// безопасное ядро: проверки NULL/уже загружена/empty name → лог → обнуление
/// слотов → загрузка → разрешение экспортов → при ошибке лог, освобождение
/// и `Sys_Error` при `crash` (иначе `MsgDev(D_ERROR, ...)`). Строка ошибки
/// обрезается до `string` (255 символов), как `Q_snprintf(errorstring, ...)`.
pub fn sys_load_library(
    info: &mut DllInfo,
    loader: &dyn DynamicLoader,
    host: &mut SysHostState,
    hooks: &dyn SysHooks,
) -> bool {
    if !info.link.is_null() {
        return true; // already loaded
    }
    let name = match &info.name {
        Some(n) if !n.is_empty() => n.clone(),
        _ => return false, // nothing to load
    };

    dll_msg_dev(host, hooks, D_NOTE, &format!("Sys_LoadLibrary: Loading {name}"));

    for slot in info.fcts.iter_mut() {
        slot.func = std::ptr::null_mut();
    }

    let handle = loader.load_library(&name);
    info.link = handle;

    let mut errorstring: Option<String> = None;
    if handle.is_null() {
        errorstring = Some(format!("Sys_LoadLibrary: couldn't load {name}\n"));
    } else {
        for slot in info.fcts.iter_mut() {
            let addr = loader.get_proc_address(handle, &slot.name);
            slot.func = addr;
            if addr.is_null() {
                errorstring = Some(format!(
                    "Sys_LoadLibrary: {name} missing or invalid function ({})\n",
                    slot.name
                ));
                break;
            }
        }
    }

    if let Some(err) = errorstring {
        let err = truncate_q_snprintf(&err, MAX_STRING);
        dll_msg_dev(host, hooks, D_NOTE, " - failed\n");
        sys_free_library(info, loader, host, hooks); // trying to free
        if info.crash {
            Sys_Error(host, hooks, &err);
        } else {
            dll_msg_dev(host, hooks, D_ERROR, &err);
        }
        return false;
    }

    dll_msg_dev(host, hooks, D_NOTE, " - ok\n");
    true
}

/// C: `void *Sys_GetProcAddress(dll_info_t *dll, const char *name)`
/// (`system.c:584-590`): без описателя/загруженной либы — `NULL`.
pub fn sys_get_proc_address(info: &DllInfo, loader: &dyn DynamicLoader, name: &str) -> *mut c_void {
    if info.link.is_null() {
        return std::ptr::null_mut();
    }
    loader.get_proc_address(info.link, name)
}

/// C: `qboolean Sys_FreeLibrary(dll_info_t *dll)` (`system.c:592-610`):
/// не загружена — `false`; при `HOST_CRASHED` модули придерживаются ради
/// отладки (`false`, `link` сохраняется); иначе выгрузка и `link = NULL`.
/// Возвращаемое значение `FreeLibrary`/`dlclose` в C игнорируется.
pub fn sys_free_library(info: &mut DllInfo, loader: &dyn DynamicLoader, host: &SysHostState, hooks: &dyn SysHooks) -> bool {
    if info.link.is_null() {
        return false;
    }
    let display_name = info.name.as_deref().unwrap_or("");
    if host.state == HOST_CRASHED {
        dll_msg_dev(host, hooks, D_NOTE, &format!("Sys_FreeLibrary: hold {display_name} for debugging\n"));
        return false;
    }
    dll_msg_dev(host, hooks, D_NOTE, &format!("Sys_FreeLibrary: Unloading {display_name}\n"));
    loader.free_library(info.link);
    info.link = std::ptr::null_mut();
    true
}

unsafe fn c_str_to_string(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        None
    } else {
        Some(CStr::from_ptr(ptr).to_string_lossy().into_owned())
    }
}

/// C-обёртка над [`sys_load_library`] для настоящего [`dll_info_t`]:
/// читает таблицу `fcts` до `name == NULL`, прогоняет ядро и записывает
/// `link` и значения слотов обратно по `void **`.
///
/// # Safety
/// `dll` — валидный или null указатель; таблицы и строки — валидные
/// C-строки до первого NUL, как ожидает оригинал.
pub unsafe fn Sys_LoadLibrary(
    dll: *mut dll_info_t,
    loader: &dyn DynamicLoader,
    host: &mut SysHostState,
    hooks: &dyn SysHooks,
) -> qboolean {
    if dll.is_null() {
        return qboolean::False;
    }
    let mut slots: Vec<DllFunctionSlot> = Vec::new();
    let mut slot_ptrs: Vec<*mut *mut c_void> = Vec::new();
    let mut p = (*dll).fcts;
    while !p.is_null() && !(*p).name.is_null() {
        let fname = c_str_to_string((*p).name).unwrap_or_default();
        let fptr = (*p).func;
        let current = if fptr.is_null() { std::ptr::null_mut() } else { *fptr };
        slots.push(DllFunctionSlot { name: fname, func: current });
        slot_ptrs.push(fptr);
        p = p.add(1);
    }
    let mut info = DllInfo {
        name: c_str_to_string((*dll).name),
        fcts: slots,
        crash: bool::from((*dll).crash),
        link: (*dll).link,
    };
    let ok = sys_load_library(&mut info, loader, host, hooks);
    (*dll).link = info.link;
    for (slot_ptr, slot) in slot_ptrs.iter().zip(info.fcts.iter()) {
        if !slot_ptr.is_null() {
            **slot_ptr = slot.func;
        }
    }
    qboolean::from(ok)
}

/// C-обёртка над [`sys_get_proc_address`].
///
/// # Safety
/// `dll`/`name` — валидные или null указатели на C-строки.
pub unsafe fn Sys_GetProcAddress(dll: *const dll_info_t, name: *const c_char, loader: &dyn DynamicLoader) -> *mut c_void {
    if dll.is_null() || (*dll).link.is_null() {
        return std::ptr::null_mut();
    }
    match c_str_to_string(name) {
        Some(n) => loader.get_proc_address((*dll).link, &n),
        None => std::ptr::null_mut(),
    }
}

/// C-обёртка над [`sys_free_library`]: пишет `link` обратно (при
/// `HOST_CRASHED` он сохраняется, как в оригинале).
///
/// # Safety
/// `dll` — валидный или null указатель.
pub unsafe fn Sys_FreeLibrary(dll: *mut dll_info_t, loader: &dyn DynamicLoader, host: &SysHostState, hooks: &dyn SysHooks) -> qboolean {
    if dll.is_null() {
        return qboolean::False;
    }
    let mut info = DllInfo {
        name: c_str_to_string((*dll).name),
        fcts: Vec::new(),
        crash: bool::from((*dll).crash),
        link: (*dll).link,
    };
    let ok = sys_free_library(&mut info, loader, host, hooks);
    (*dll).link = info.link;
    qboolean::from(ok)
}

// =====================================================================
// Сообщения ОС: Sys_SendKeyEvents / Sys_WaitForQuit (Win32-цикл)
// =====================================================================

/// Абстракция Win32 message loop из `Sys_SendKeyEvents`/`Sys_WaitForQuit`
/// (`system.c:514-528,619-641`); вне Win32 обе функции — пустые.
/// REALIZATION: дефолты — буквально не-Win32 ветка C: сообщений никогда
/// нет, `last_message_was_quit()` сразу `true`, поэтому оба цикла —
/// no-op. Win32-реализации интегратор подаёт своим трейтом поверх.
pub trait MessagePump {
    /// `PeekMessage(..., PM_NOREMOVE) != 0` (на Linux всегда `false`).
    fn peek_message(&self) -> bool {
        false
    }
    /// `GetMessage(...) != 0` (`false` == `WM_QUIT` → `Sys_Quit`);
    /// на Linux недостижимо (peek всегда пуст).
    fn get_message(&self) -> bool {
        false
    }
    /// `PeekMessage(..., PM_REMOVE) != 0` (на Linux всегда `false`).
    fn peek_remove_message(&self) -> bool {
        false
    }
    /// `TranslateMessage` (на Linux no-op).
    fn translate_message(&self) {}
    /// `DispatchMessage` (на Linux no-op).
    fn dispatch_message(&self) {}
    /// Текущее сообщение — `WM_QUIT` (`msg.message == WM_QUIT`);
    /// на Linux `true` сразу, чтобы `Sys_WaitForQuit` не крутился.
    fn last_message_was_quit(&self) -> bool {
        true
    }
    /// `Sys_Quit()` при `GetMessage == 0`; обязан расходиться/паниковать —
    /// в C после него `TranslateMessage` недостижим. На Linux недостижимо
    /// из циклов выше; дефолт — `exit(0)`.
    fn quit(&self) {
        std::process::exit(0)
    }
    /// Сон между проверками в `Sys_WaitForQuit` (реальный по умолчанию).
    fn sleep_ms(&self, msec: u32) {
        Sys_Sleep(msec);
    }
}

/// C: `void Sys_SendKeyEvents(void)` (`system.c:514-528`), Win32-цикл
/// целиком: пока `PeekMessage` — `GetMessage` (0 → `quit()`), затем
/// `TranslateMessage` + `DispatchMessage`.
pub fn Sys_SendKeyEvents(pump: &dyn MessagePump) {
    while pump.peek_message() {
        if !pump.get_message() {
            pump.quit();
        }
        pump.translate_message();
        pump.dispatch_message();
    }
}

/// C: `void Sys_WaitForQuit(void)` (`system.c:619-641`), Win32-цикл:
/// пока не `WM_QUIT` — обработать сообщение или `Sys_Sleep(20)`.
/// (Ветка `XASH_W32CON` с `Wcon_RegisterHotkeys()` — платформенный хук,
/// здесь не вызывается; см. NEEDS.)
pub fn Sys_WaitForQuit(pump: &dyn MessagePump) {
    while !pump.last_message_was_quit() {
        if pump.peek_remove_message() {
            pump.translate_message();
            pump.dispatch_message();
        } else {
            pump.sleep_ms(20);
        }
    }
}

/// REALIZATION (Linux): пустой pump — `Sys_SendKeyEvents`/
/// `Sys_WaitForQuit` на Linux пусты (`#ifdef _WIN32`, `system.c:514-528,619-641`).
#[derive(Debug, Clone, Copy, Default)]
pub struct LinuxMessagePump;

impl MessagePump for LinuxMessagePump {}

// =====================================================================
// REALIZATION (Linux): sys_con.c + crashhandler.c + DEBUG_BREAK + CPU
// =====================================================================

/// `struct tm` (glibc): 9 `int` + `long tm_gmtoff` + `char *tm_zone`.
#[cfg(unix)]
#[repr(C)]
struct TmRt {
    tm_sec: c_int,
    tm_min: c_int,
    tm_hour: c_int,
    tm_mday: c_int,
    tm_mon: c_int,
    tm_year: c_int,
    tm_wday: c_int,
    tm_yday: c_int,
    tm_isdst: c_int,
    tm_gmtoff: std::os::raw::c_long,
    tm_zone: *const c_char,
}

#[cfg(unix)]
extern "C" {
    fn time(t: *mut i64) -> i64;
    fn localtime_r(timep: *const i64, result: *mut TmRt) -> *mut TmRt;
}

/// `(mon 0..11, mday, year, hour, min, sec)` локального времени или `None`.
#[cfg(unix)]
fn local_time_parts() -> Option<(c_int, c_int, c_int, c_int, c_int, c_int)> {
    let mut now: i64 = 0;
    let mut tm = TmRt {
        tm_sec: 0, tm_min: 0, tm_hour: 0, tm_mday: 0, tm_mon: 0, tm_year: 0,
        tm_wday: 0, tm_yday: 0, tm_isdst: 0, tm_gmtoff: 0, tm_zone: std::ptr::null(),
    };
    unsafe {
        time(&mut now);
        if localtime_r(&now, &mut tm).is_null() {
            return None;
        }
    }
    Some((tm.tm_mon, tm.tm_mday, tm.tm_year + 1900, tm.tm_hour, tm.tm_min, tm.tm_sec))
}

#[cfg(not(unix))]
fn local_time_parts() -> Option<(c_int, c_int, c_int, c_int, c_int, c_int)> {
    None
}

/// `strftime("[%H:%M:%S] ")` из `Sys_PrintLog` (`sys_con.c:181`).
fn sys_log_short_time() -> String {
    match local_time_parts() {
        Some((_, _, _, h, m, s)) => format!("[{h:02}:{m:02}:{s:02}] "),
        None => String::new(),
    }
}

/// `strftime("[%Y:%m:%d|%H:%M:%S]")` из `Sys_PrintLog` (`sys_con.c:236`).
fn sys_log_full_time() -> String {
    match local_time_parts() {
        Some((mon, day, year, h, m, s)) => {
            format!("[{year:04}:{:02}:{day:02}|{h:02}:{m:02}:{s:02}]", mon + 1)
        }
        None => String::new(),
    }
}

/// `Q_timestamp(TIME_FULL)`: `"%b%d %Y [%H:%M.%S]"` (`crtlib.c:297`).
fn sys_timestamp_full() -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    match local_time_parts() {
        Some((mon, day, year, h, m, s)) => {
            let abbr = MONTHS.get(mon as usize).copied().unwrap_or("???");
            format!("{abbr}{day:02} {year} [{h:02}:{m:02}.{s:02}]")
        }
        None => String::new(),
    }
}

/// Разделитель баннеров `sys_con.c`: 80 знаков `=`.
fn sys_log_separator() -> String {
    "=".repeat(80)
}

/// Внутреннее состояние `static LogData s_ld` (`sys_con.c:26-34`) + ввода.
struct LinuxConsoleInner {
    log_active: bool,
    file: Option<std::fs::File>,
    logfileno: c_int,
    lastchar: u8,
    input_line: Vec<u8>,
}

/// REALIZATION (Linux): конфигурируемая реализация `sys_con.c`
/// (`Sys_InitLog`/`Sys_CloseLog`/`Sys_PrintLog`/`Sys_LogFileNo`,
/// `Sys_Input`, `Sys_DestroyConsole`) + не-Win32 ветки `Wcon_*`.
/// Поля-конфиг повторяют то, что C читает из глобалок движка
/// (`Sys_CheckParm("-log")`, `host.developer`, `host.change_game`,
/// `host.state`, `host.finalmsg`); дефолт — C-нулевые значения
/// (`log_path = "engine.log"`, `input_fd = 0`). Баннеры опускают
/// `(build %i, os-arch)` — `Q_buildnum`/`Q_buildos` вне этого батча.
pub struct LinuxPlatform {
    pub minus_log: bool,
    pub developer: c_int,
    pub change_game: bool,
    pub host_state: host_state,
    pub finalmsg: String,
    pub log_path: String,
    pub input_fd: c_int,
    inner: std::sync::Mutex<LinuxConsoleInner>,
}

impl Default for LinuxPlatform {
    fn default() -> Self {
        LinuxPlatform {
            minus_log: false,
            developer: 0,
            change_game: false,
            host_state: HOST_INIT,
            finalmsg: String::new(),
            log_path: "engine.log".to_string(),
            input_fd: 0,
            inner: std::sync::Mutex::new(LinuxConsoleInner {
                log_active: false,
                file: None,
                logfileno: -1,
                lastchar: 0,
                input_line: Vec::new(),
            }),
        }
    }
}

impl LinuxPlatform {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock_inner(&self) -> std::sync::MutexGuard<'_, LinuxConsoleInner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `Sys_PrintLog` (`sys_con.c:161-240`, ветка без `COLORIZE_CONSOLE`):
    /// в начало строки — `[HH:MM:SS] ` в stdout, `[YYYY:MM:DD|HH:MM:SS]`
    /// в файл (продолжение строки в файле — с ведущим пробелом, как
    /// `"%s %s"` с пустым `logtime`); пустое сообщение `lastchar` не трогает
    /// (в C чтение `pMsg[-1]` — UB, здесь guard).
    fn print_log_inner(&self, msg: &[u8]) {
        let mut inner = self.lock_inner();
        let line_start = inner.lastchar == 0 || inner.lastchar == b'\n';
        let mut out = std::io::stdout().lock();
        if line_start {
            let _ = out.write_all(sys_log_short_time().as_bytes());
        }
        let _ = out.write_all(msg);
        let _ = out.flush();
        drop(out);
        if let Some(file) = inner.file.as_mut() {
            if line_start {
                let _ = file.write_all(sys_log_full_time().as_bytes());
            }
            let _ = file.write_all(b" ");
            let _ = file.write_all(msg);
            let _ = file.flush();
        }
        if let Some(&last) = msg.last() {
            inner.lastchar = last;
        }
    }

    /// `Sys_InitLog` (`sys_con.c:121-159`): баннер в stdout; при
    /// `-log` и `developer != 0` — файл `log_path` (`"a"` при
    /// `change_game`, иначе `"w"`), баннер пишется и туда.
    /// При неудаче открытия — stderr-предупреждение вместо
    /// `MsgDev`+`Sys_Warn` (хуков у платформы нет).
    fn init_log_inner(&self) {
        let sep = sys_log_separator();
        let banner = format!("{sep}\n\tXash3D FWGS started at {}\n{sep}\n", sys_timestamp_full());
        let mut inner = self.lock_inner();
        inner.logfileno = -1;
        inner.log_active = self.minus_log && self.developer != 0;
        {
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(banner.as_bytes());
            let _ = out.flush();
        }
        if inner.log_active {
            let mut opts = std::fs::OpenOptions::new();
            opts.write(true).create(true);
            if self.change_game {
                opts.append(true);
            } else {
                opts.truncate(true);
            }
            match opts.open(&self.log_path) {
                Ok(mut file) => {
                    #[cfg(unix)]
                    {
                        use std::os::unix::io::AsRawFd;
                        inner.logfileno = file.as_raw_fd();
                    }
                    let _ = file.write_all(banner.as_bytes());
                    let _ = file.flush();
                    inner.file = Some(file);
                }
                Err(_) => {
                    inner.log_active = false;
                    let _ = write!(
                        std::io::stderr(),
                        "Sys_InitLog: can't create log file {}\n",
                        self.log_path
                    );
                }
            }
        }
    }

    /// `Sys_CloseLog` (`sys_con.c:79-111`): событие по `host_state`
    /// (`crashed`/`stopped with error`/`stopped`/`finalmsg` обрезан до 63
    /// символов, как `Q_strncpy(..., 64)`), футер в stdout и файл, файл
    /// закрывается (в C `logfileno` при этом остаётся старым — сохранено).
    fn close_log_inner(&self) {
        let event_name: String = match self.host_state {
            HOST_CRASHED => "crashed".to_string(),
            HOST_ERR_FATAL => "stopped with error".to_string(),
            _ => {
                if !self.change_game {
                    "stopped".to_string()
                } else {
                    self.finalmsg.chars().take(63).collect()
                }
            }
        };
        let sep = sys_log_separator();
        let footer = format!("{sep}\n\tXash3D FWGS {event_name} at {}\n{sep}\n", sys_timestamp_full());
        let mut inner = self.lock_inner();
        {
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(footer.as_bytes());
            let _ = out.flush();
        }
        if let Some(mut file) = inner.file.take() {
            let _ = file.write_all(footer.as_bytes());
            let _ = file.flush();
        }
    }

    /// `Sys_LogFileNo` (`sys_con.c:242-246`): `-1` до открытия; `fflush`
    /// только при открытом файле (в C при `-1`/NULL — `fflush(NULL)`,
    /// glibc-эквивалент «сбросить всё»; здесь guard).
    fn log_file_no_inner(&self) -> c_int {
        let mut inner = self.lock_inner();
        if let Some(file) = inner.file.as_mut() {
            let _ = file.flush();
        }
        inner.logfileno
    }

    /// `Sys_Input` (`sys_con.c:36-68`, ветка `USE_SELECT`): опрос
    /// `input_fd` неблокирующим `poll(0)` + чтение по байту; строка
    /// (с `\n`) или >1022 байт — возврат, иначе частичная строка
    /// копится между вызовами (статические `line`/`len` в C); пустой
    /// результат — то же, что `NULL` в C на Linux без данных.
    fn input_inner(&self) -> String {
        #[cfg(unix)]
        {
            #[repr(C)]
            struct PollFdRt {
                fd: c_int,
                events: i16,
                revents: i16,
            }
            extern "C" {
                fn poll(fds: *mut PollFdRt, nfds: std::os::raw::c_ulong, timeout: c_int) -> c_int;
                fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
            }
            const POLLIN: i16 = 0x1;
            let mut inner = self.lock_inner();
            loop {
                let mut pfd = PollFdRt { fd: self.input_fd, events: POLLIN, revents: 0 };
                if unsafe { poll(&mut pfd, 1, 0) } <= 0 {
                    return String::new();
                }
                let mut byte = [0u8; 1];
                if unsafe { read(self.input_fd, byte.as_mut_ptr() as *mut c_void, 1) } != 1 {
                    return String::new();
                }
                let len_before = inner.input_line.len();
                let b = byte[0];
                inner.input_line.push(b);
                if b == b'\n' || len_before > 1022 {
                    let line = std::mem::take(&mut inner.input_line);
                    return String::from_utf8_lossy(&line).into_owned();
                }
            }
        }
        #[cfg(not(unix))]
        {
            String::new()
        }
    }

    /// `Sys_DestroyConsole` (`sys_con.c:70-77`): `MsgDev(D_NOTE, ...)` —
    /// гейт `developer >= D_NOTE` как в `MsgDev`, затем обычный print-log.
    fn destroy_console_inner(&self) {
        if self.developer >= D_NOTE {
            self.print_log_inner(b"Sys_DestroyConsole: Exiting!\n");
        }
    }
}

static GLOBAL_PLATFORM: OnceLock<LinuxPlatform> = OnceLock::new();

/// Глобальный [`LinuxPlatform`] с дефолт-конфигом — состояние свободных
/// C-функций `Sys_InitLog`/`Sys_CloseLog`/`Sys_PrintLog`/`Sys_LogFileNo`/
/// `Sys_Input`/`Sys_DestroyConsole` и дефолтов трейтов. Нужен файл лога —
/// собирайте свой `LinuxPlatform` с `minus_log`/`developer` и зовите
/// напрямую (свободные формы не видят `host.*`/`argv` этого порта).
pub fn global_platform() -> &'static LinuxPlatform {
    GLOBAL_PLATFORM.get_or_init(LinuxPlatform::default)
}

/// `DEBUG_BREAK` (`system.c:143-152`): только если трейсится —
/// `int3` на x86/x86_64, `raise(SIGINT)` на прочем Unix.
pub fn sys_debugger_break() {
    if !Sys_DebuggerPresent() {
        return;
    }
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    unsafe {
        std::arch::asm!("int3");
    }
    #[cfg(all(unix, not(any(target_arch = "x86", target_arch = "x86_64"))))]
    {
        extern "C" {
            fn raise(sig: c_int) -> c_int;
        }
        unsafe {
            raise(2); // SIGINT
        }
    }
    #[cfg(not(any(unix, target_arch = "x86", target_arch = "x86_64")))]
    {
        // Не-Unix и не-x86: нейтральный no-op; `DEBUG_BREAK` Win32-ветки —
        // интегратору.
    }
}

/// `Sys_CheckMMX` детект: тела в дереве нет (только объявление
/// `system.h:106`), реализация — `cpuid` через std-детект; не-x86 — `false`.
pub fn sys_check_mmx() -> bool {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        std::arch::is_x86_feature_detected!("mmx")
    }
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    {
        false
    }
}

/// `Sys_CheckSSE` детект: тела в дереве нет (`system.h:107`), как [`sys_check_mmx`].
pub fn sys_check_sse() -> bool {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        std::arch::is_x86_feature_detected!("sse")
    }
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    {
        false
    }
}

/// glibc `struct sigaction`: handler + `sigset_t` (128 байт) + flags + restorer.
#[cfg(unix)]
#[repr(C)]
#[derive(Clone, Copy)]
struct SigActionRt {
    handler: usize,
    mask: [u64; 16],
    flags: c_int,
    restorer: *mut c_void,
}

#[cfg(unix)]
const SIGACTION_ZERO: SigActionRt = SigActionRt {
    handler: 0,
    mask: [0; 16],
    flags: 0,
    restorer: std::ptr::null_mut(),
};

/// Сигналы из `Sys_SetupCrashHandler` (`crashhandler.c:373-382`), Linux-номера.
#[cfg(unix)]
const SYS_CRASH_SIGNALS: [c_int; 4] = [11, 6, 7, 4]; // SIGSEGV SIGABRT SIGBUS SIGILL
#[cfg(unix)]
const SYS_SA_SIGINFO: c_int = 0x0000_0004;
#[cfg(unix)]
const SYS_SA_ONSTACK: c_int = 0x0800_0000;

#[cfg(unix)]
static mut OLD_CRASH_ACTIONS: [SigActionRt; 4] = [SIGACTION_ZERO; 4];

/// Минимальный обработчик `Sys_Crash`: первая строка в stderr + `_exit(127)`
/// (`host.crashed = true` перед `Sys_Quit` в C). Полный backtrace
/// (`printframe`/`dladdr`/регистры ucontext), `MSGBOX`, `CL_Crashed` —
/// движок вне батча, см. SUMMARY NEEDS. Только signal-safe `write`.
#[cfg(unix)]
extern "C" fn sys_crash_handler(sig: c_int, _info: *mut c_void, _ctx: *mut c_void) {
    extern "C" {
        fn write(fd: c_int, buf: *const c_void, count: usize) -> isize;
        fn _exit(status: c_int) -> !;
    }
    let mut buf = [0u8; 48];
    let prefix = b"Sys_Crash: signal ";
    buf[..prefix.len()].copy_from_slice(prefix);
    let mut n = prefix.len();
    let mut digits = [0u8; 10];
    let mut dlen = 0usize;
    let mut v = sig as u32;
    if v == 0 {
        digits[dlen] = b'0';
        dlen += 1;
    }
    while v > 0 {
        digits[dlen] = b'0' + (v % 10) as u8;
        dlen += 1;
        v /= 10;
    }
    while dlen > 0 {
        dlen -= 1;
        buf[n] = digits[dlen];
        n += 1;
    }
    buf[n] = b'\n';
    n += 1;
    unsafe {
        write(2, buf.as_ptr() as *const c_void, n);
        _exit(127);
    }
}

#[cfg(unix)]
extern "C" {
    fn sigaction(sig: c_int, act: *const SigActionRt, old: *mut SigActionRt) -> c_int;
}

/// Текущий libc-хэндлер сигнала (`sa_sigaction` как `usize`) — для тестов.
#[cfg(unix)]
fn crash_handler_pointer(sig: c_int) -> usize {
    let mut old = SIGACTION_ZERO;
    unsafe {
        sigaction(sig, std::ptr::null(), &mut old);
    }
    old.handler
}

/// REALIZATION: установка `sys_crash_handler` на SEGV/ABRT/BUS/ILL с
/// `SA_SIGINFO|SA_ONSTACK`, старые экшены — в `OLD_CRASH_ACTIONS`
/// (аналог `oldFilter` в `crashhandler.c:261,373-382`).
pub fn sys_setup_crash_handler() {
    #[cfg(unix)]
    unsafe {
        let old_base =
            std::ptr::addr_of_mut!(OLD_CRASH_ACTIONS).cast::<SigActionRt>();
        for (i, &sig) in SYS_CRASH_SIGNALS.iter().enumerate() {
            let mut act = SIGACTION_ZERO;
            let handler_ptr: *const c_void = sys_crash_handler as *const c_void;
            act.handler = handler_ptr as usize;
            act.flags = SYS_SA_SIGINFO | SYS_SA_ONSTACK;
            sigaction(sig, &act, old_base.add(i));
        }
    }
}

/// REALIZATION: вернуть сохранённые экшены (`crashhandler.c:384-390`).
pub fn sys_restore_crash_handler() {
    #[cfg(unix)]
    unsafe {
        let old_base =
            std::ptr::addr_of_mut!(OLD_CRASH_ACTIONS).cast::<SigActionRt>();
        for (i, &sig) in SYS_CRASH_SIGNALS.iter().enumerate() {
            sigaction(sig, old_base.add(i), std::ptr::null_mut());
        }
    }
}

impl SysHooks for LinuxPlatform {
    /// Дефолт трейта (stdout-лог) — то же, что `sys_print_log` дефолтом.
    fn sys_print_log(&self, msg: &[u8]) {
        self.print_log_inner(msg);
    }
    // Остальное — дефолты трейта (standalone-Linux семантика).
}

impl SysConsolePlatform for LinuxPlatform {
    fn input(&self) -> String {
        self.input_inner()
    }
    fn destroy_console(&self) {
        self.destroy_console_inner();
    }
    fn init_log(&self) {
        self.init_log_inner();
    }
    fn close_log(&self) {
        self.close_log_inner();
    }
    fn print_log(&self, msg: &[u8]) {
        self.print_log_inner(msg);
    }
    fn log_file_no(&self) -> c_int {
        self.log_file_no_inner()
    }
    fn setup_crash_handler(&self) {
        sys_setup_crash_handler();
    }
    fn restore_crash_handler(&self) {
        sys_restore_crash_handler();
    }
    fn check_mmx(&self) -> bool {
        sys_check_mmx()
    }
    fn check_sse(&self) -> bool {
        sys_check_sse()
    }
    // Wcon_* на Linux нет (Win32-консоль) — no-op, как отсутствие веток XASH_W32CON.
    fn wcon_show_console(&self, _show: bool) {}
    fn wcon_print(&self, _msg: &[u8]) {}
    fn wcon_init(&self) {}
    fn wcon_create_console(&self) {}
    fn wcon_destroy_console(&self) {}
    fn wcon_disable_input(&self) {}
    fn wcon_clear(&self) {}
    fn wcon_input(&self) -> String {
        String::new()
    }
}

// =====================================================================
// Трейт остальных платформенных функций из system.h
// (sys_con.c / con_win.c / crashhandler.c — вне этой пары файлов)
// =====================================================================

/// Декларации `system.h`, чьи тела живут в других файлах
/// (`sys_con.c`, `platform/win32/con_win.c`, `crashhandler.c`): `Sys_Input`,
/// `Sys_DestroyConsole`, `Sys_InitLog`/`Sys_CloseLog`/`Sys_PrintLog`/
/// `Sys_LogFileNo`, `Sys_SetupCrashHandler`/`Sys_RestoreCrashHandler`,
/// `Sys_CheckMMX`/`Sys_CheckSSE`, все `Wcon_*`. REALIZATION: дефолты —
/// настоящие Linux-реализации через глобальный [`LinuxPlatform`]
/// (лог/ввод/`poll`, crash-handler, CPU-детект); `Wcon_*` на Linux —
/// no-op/пусто, как отсутствие веток `XASH_W32CON`. Конфигурируемый
/// вариант — [`LinuxPlatform`] со своими полями.
pub trait SysConsolePlatform {
    fn input(&self) -> String {
        global_platform().input_inner()
    }
    fn destroy_console(&self) {
        global_platform().destroy_console_inner();
    }
    fn init_log(&self) {
        global_platform().init_log_inner();
    }
    fn close_log(&self) {
        global_platform().close_log_inner();
    }
    fn print_log(&self, msg: &[u8]) {
        global_platform().print_log_inner(msg);
    }
    fn log_file_no(&self) -> c_int {
        global_platform().log_file_no_inner()
    }
    fn setup_crash_handler(&self) {
        sys_setup_crash_handler();
    }
    fn restore_crash_handler(&self) {
        sys_restore_crash_handler();
    }
    fn check_mmx(&self) -> bool {
        sys_check_mmx()
    }
    fn check_sse(&self) -> bool {
        sys_check_sse()
    }
    fn wcon_show_console(&self, _show: bool) {}
    fn wcon_print(&self, _msg: &[u8]) {}
    fn wcon_init(&self) {}
    fn wcon_create_console(&self) {}
    fn wcon_destroy_console(&self) {}
    fn wcon_disable_input(&self) {}
    fn wcon_clear(&self) {}
    fn wcon_input(&self) -> String {
        String::new()
    }
}

// ---- свободные C-функции: REALIZATION на глобальном LinuxPlatform ----

/// C: `qboolean Sys_CheckMMX(void)` (`system.h:106`); тела в дереве нет —
/// детект через [`sys_check_mmx`].
pub fn Sys_CheckMMX() -> qboolean {
    qboolean::from(sys_check_mmx())
}

/// C: `qboolean Sys_CheckSSE(void)` (`system.h:107`); тела в дереве нет —
/// детект через [`sys_check_sse`].
pub fn Sys_CheckSSE() -> qboolean {
    qboolean::from(sys_check_sse())
}

/// C: `void Sys_SetupCrashHandler(void)` (`system.h:99`, `crashhandler.c`):
/// минимальный Linux-handler, см. [`sys_setup_crash_handler`].
pub fn Sys_SetupCrashHandler() {
    sys_setup_crash_handler();
}

/// C: `void Sys_RestoreCrashHandler(void)` (`system.h:100`): см.
/// [`sys_restore_crash_handler`].
pub fn Sys_RestoreCrashHandler() {
    sys_restore_crash_handler();
}

/// C: `char *Sys_Input(void)` (`system.h:118`, `sys_con.c`): строка из
/// глобального ввода (`poll` stdin) или NULL, как в C без данных.
/// Указатель — на статический буфер этого вызова (как `static line` в C),
/// жив до следующего `Sys_Input`.
pub fn Sys_Input() -> *const c_char {
    static LAST_INPUT: OnceLock<std::sync::Mutex<CString>> = OnceLock::new();
    let text = global_platform().input_inner();
    if text.is_empty() {
        // готовой строки нет (частичная могла накопиться внутри) — NULL, как в C
        return std::ptr::null();
    }
    let slot_mutex = LAST_INPUT.get_or_init(|| {
        std::sync::Mutex::new(CString::new("").unwrap_or_else(|_| CString::new("").unwrap()))
    });
    let mut slot = slot_mutex.lock().unwrap_or_else(|e| e.into_inner());
    *slot = CString::new(text.as_bytes()).unwrap_or_else(|_| CString::new("").unwrap());
    slot.as_ptr()
}

/// C: `void Sys_DestroyConsole(void)` (`system.h:119`): глобальный вариант
/// [`LinuxPlatform::destroy_console_inner`] (гейт `developer >= D_NOTE`).
pub fn Sys_DestroyConsole() {
    global_platform().destroy_console_inner();
}

/// C: `void Sys_InitLog(void)` (`system.h:110,121`): глобальный вариант,
/// дефолт-конфиг (без `-log`-файла — свободная форма не видит `argv`/`host`).
pub fn Sys_InitLog() {
    global_platform().init_log_inner();
}

/// C: `void Sys_CloseLog(void)` (`system.h:111,120`): глобальный вариант.
pub fn Sys_CloseLog() {
    global_platform().close_log_inner();
}

/// C: `void Sys_PrintLog(const char *pMsg)` (`system.h:109,122`):
/// глобальный print-log; NULL — ничего (в C это UB на `strlen`).
pub fn Sys_PrintLog(msg: *const c_char) {
    if msg.is_null() {
        return;
    }
    let bytes = unsafe { CStr::from_ptr(msg) }.to_bytes();
    global_platform().print_log_inner(bytes);
}

/// C: `int Sys_LogFileNo(void)` (`system.h:113,123`): глобальный вариант
/// (`-1`, пока файл не открыт).
pub fn Sys_LogFileNo() -> c_int {
    global_platform().log_file_no_inner()
}

/// REALIZATION (Linux): `Wcon_ShowConsole` (`con_win.c:426-438`) — в C
/// ранний выход при `!s_wcd.hWnd || show == status`; без Win32-окна
/// `hWnd` всегда 0, поэтому no-op для любого `show` (как трейтовые
/// `wcon_*` дефолты выше).
pub fn Wcon_ShowConsole(_show: qboolean) {}

/// REALIZATION (Linux): `Wcon_Print` (`con_win.c:215-232`) пишет только
/// в окно Win32-консоли (`hwndBuffer`), которого на Linux нет; текст
/// уже уходит в stdout/лог через `Sys_PrintLog` ветки `XASH_W32CON`
/// (`system.c:867`). NULL не разыменовывается (в C это UB в `Q_strlen`).
pub fn Wcon_Print(_msg: *const c_char) {}

/// REALIZATION: `Wcon_Init` (`con_win.c:363-366`) — пустая функция и в
/// оригинале.
pub fn Wcon_Init() {}

/// REALIZATION (Linux): `Wcon_CreateConsole` (`con_win.c:242-354`)
/// создаёт Win32-окно; на Linux консоль не создаётся (файл целиком под
/// `#ifdef XASH_W32CON`, вызовы в C только под тем же флагом).
pub fn Wcon_CreateConsole() {}

/// REALIZATION (Linux): `Wcon_DestroyConsole` (`con_win.c:375-404`) —
/// уничтожает то же отсутствующее окно; no-op.
pub fn Wcon_DestroyConsole() {}

/// REALIZATION (Linux): `Wcon_DisableInput` (`con_win.c:60-65`) — Win32
/// сообщения полям ввода отсутствующего окна; no-op.
pub fn Wcon_DisableInput() {}

/// REALIZATION (Linux): `Wcon_Clear` (`con_win.c:73-79`) — чистит буфер
/// отсутствующего окна; no-op.
pub fn Wcon_Clear() {}

/// REALIZATION (Linux): `Wcon_Input` (`con_win.c:413-424`) — NULL, пока
/// в поле ввода окна ничего не отправлено (`consoleText[0] == 0`);
/// Win32-окна на Linux нет, так что ветка пустого ввода — единственная
/// (как `Sys_Input` без `USE_SELECT`/`XASH_W32CON` в `sys_con.c:67`).
pub fn Wcon_Input() -> *const c_char {
    std::ptr::null()
}

// =====================================================================
// Тесты
// =====================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::sync::Mutex;

    // ---- фейки ----

    static STATE_LOCK: Mutex<()> = Mutex::new(());

    #[derive(Default)]
    struct FakeHooks {
        events: RefCell<Vec<String>>,
    }
    impl FakeHooks {
        fn rec(&self, s: String) {
            self.events.borrow_mut().push(s);
        }
        fn take(&self) -> Vec<String> {
            std::mem::take(&mut *self.events.borrow_mut())
        }
    }
    fn lossy(b: &[u8]) -> String {
        String::from_utf8_lossy(b).into_owned()
    }
    impl SysHooks for FakeHooks {
        fn con_print(&self, msg: &[u8]) {
            self.rec(format!("con:{}", lossy(msg)));
        }
        fn sys_print_log(&self, msg: &[u8]) {
            self.rec(format!("log:{}", lossy(msg)));
        }
        fn rcon_print(&self, msg: &[u8]) {
            self.rec(format!("rcon:{}", lossy(msg)));
        }
        fn wcon_print(&self, msg: &[u8]) {
            self.rec(format!("wcon:{}", lossy(msg)));
        }
        fn wcon_show_console(&self, show: bool) {
            self.rec(format!("wconshow:{show}"));
        }
        fn wcon_disable_input(&self) {
            self.rec("wcondisable".to_string());
        }
        fn show_message_box(&self, title: &str, text: &str) {
            self.rec(format!("msgbox:{title}:{text}"));
        }
        fn hide_window(&self) {
            self.rec("hide".to_string());
        }
        fn sv_sys_error(&self, text: &str) {
            self.rec(format!("sv:{text}"));
        }
        fn host_shutdown(&self) {
            self.rec("shutdown".to_string());
        }
        fn wait_for_quit(&self) {
            self.rec("waitquit".to_string());
        }
        fn debugger_break(&self) {
            self.rec("debugbreak".to_string());
        }
        fn sleep_ms(&self, msec: u32) {
            self.rec(format!("sleep:{msec}"));
        }
        fn exit_process(&self, code: c_int) -> ! {
            panic!("exit:{code}");
        }
    }

    fn catch_exit<F: FnOnce()>(f: F) -> String {
        match catch_unwind(AssertUnwindSafe(f)) {
            Ok(()) => panic!("expected exit_process panic"),
            Err(e) => e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default(),
        }
    }

    fn sentinel() -> *mut c_void {
        std::ptr::without_provenance_mut(0x1234usize)
    }

    struct FakeLoader {
        fail_load: bool,
        missing: Vec<String>,
        freed: RefCell<Vec<usize>>,
        loads: RefCell<Vec<String>>,
    }
    impl FakeLoader {
        fn new() -> Self {
            FakeLoader {
                fail_load: false,
                missing: Vec::new(),
                freed: RefCell::new(Vec::new()),
                loads: RefCell::new(Vec::new()),
            }
        }
    }
    impl DynamicLoader for FakeLoader {
        fn load_library(&self, name: &str) -> *mut c_void {
            self.loads.borrow_mut().push(name.to_string());
            if self.fail_load {
                std::ptr::null_mut()
            } else {
                sentinel()
            }
        }
        fn get_proc_address(&self, handle: *mut c_void, name: &str) -> *mut c_void {
            assert_eq!(handle, sentinel());
            if self.missing.iter().any(|m| m == name) {
                std::ptr::null_mut()
            } else {
                sentinel()
            }
        }
        fn free_library(&self, handle: *mut c_void) {
            self.freed.borrow_mut().push(handle as usize);
        }
    }

    // ---- время ----

    #[test]
    fn perf_counter_and_timespec_math() {
        assert_eq!(perf_counter_to_seconds(1000, 250, 1000), 0.75);
        assert_eq!(perf_counter_to_seconds(0, 0, 10_000_000), 0.0);
        assert!((timespec_to_double(3, 500_000_000) - 3.5).abs() < 1e-12);
        assert_eq!(timespec_to_double(0, 0), 0.0);
        // константы TIMER_* (backends.h)
        assert_eq!((TIMER_SDL, TIMER_LINUX, TIMER_WIN32), (1, 2, 3));
    }

    #[test]
    fn double_time_monotonic_and_sleep_clamp() {
        let a = Sys_DoubleTime();
        let b = Sys_DoubleTime();
        assert!(a >= 0.0 && b >= a);
        assert_eq!(sys_sleep_clamped_ms(0), 0);
        assert_eq!(sys_sleep_clamped_ms(5), 5);
        assert_eq!(sys_sleep_clamped_ms(1000), 1000);
        assert_eq!(sys_sleep_clamped_ms(5000), 1000);
        Sys_Sleep(0); // только ранний выход, без реального сна
    }

    // ---- командная строка ----

    fn sample_cmdline() -> CommandLine {
        CommandLine::new(
            vec![
                "xash".into(),
                "-dev".into(),
                "1".into(),
                "+map".into(),
                "crossfire".into(),
                "-GAME".into(),
                "+menu_main".into(),
            ],
            true,
        )
    }

    #[test]
    fn check_parm_positions_and_case() {
        let cl = sample_cmdline();
        assert_eq!(cl.Sys_CheckParm("-dev"), 1);
        assert_eq!(cl.Sys_CheckParm("-DEV"), 1);
        assert_eq!(cl.Sys_CheckParm("+MAP"), 3);
        assert_eq!(cl.Sys_CheckParm("xash"), 0); // argv[0] не ищется
        assert_eq!(cl.Sys_CheckParm("-nope"), 0);
        assert_eq!(cl.argc(), 7);
    }

    #[test]
    fn get_parm_from_cmdline_values() {
        let cl = sample_cmdline();
        assert_eq!(cl._Sys_GetParmFromCmdLine("-dev"), Some("1".to_string()));
        assert_eq!(cl._Sys_GetParmFromCmdLine("+map"), Some("crossfire".to_string()));
        assert_eq!(cl._Sys_GetParmFromCmdLine("-nope"), None);
        // параметр последним — guard argv[argc+1] == NULL (см. doc)
        assert_eq!(cl._Sys_GetParmFromCmdLine("+menu_main"), None);
    }

    #[test]
    fn get_parm_buf_writes_and_truncates() {
        let cl = sample_cmdline();
        let mut buf = [0u8; 8];
        let rc = unsafe {
            cl.Sys_GetParmFromCmdLineBuf("+map", buf.as_mut_ptr() as *mut c_char, buf.len())
        };
        assert_eq!(rc, qboolean::True);
        // "crossfire" обрезан до 7 символов + NUL
        assert_eq!(&buf, b"crossfi\0");
        let rc = unsafe {
            cl.Sys_GetParmFromCmdLineBuf("-nope", buf.as_mut_ptr() as *mut c_char, buf.len())
        };
        assert_eq!(rc, qboolean::False);
    }

    #[test]
    fn parse_command_line_censors() {
        let mut cl = sample_cmdline();
        cl.Sys_ParseCommandLine();
        assert_eq!(cl.argv[3], "censored");
        assert_eq!(cl.argv[5], "censored"); // -GAME регистронезависимо
        assert_eq!(cl.argv[1], "-dev");
        assert_eq!(cl.argv[4], "crossfire");
        // change_game == false — ничего не трогаем
        let mut cl2 = CommandLine::new(vec!["+map".into(), "x".into()], false);
        cl2.Sys_ParseCommandLine();
        assert_eq!(cl2.argv[0], "+map");
    }

    #[test]
    fn merge_command_line_menu_censor() {
        let mut cl = sample_cmdline();
        cl.Sys_MergeCommandLine(true);
        assert_eq!(cl.argv[6], "censored");
        assert_eq!(cl.argv[3], "+map"); // только +menu_
        let mut cl2 = sample_cmdline();
        cl2.Sys_MergeCommandLine(false); // не dedicated
        assert_eq!(cl2.argv[6], "+menu_main");
        let mut cl3 = CommandLine::new(vec!["+MENU_FOO".into()], false);
        cl3.Sys_MergeCommandLine(true); // change_game == false
        assert_eq!(cl3.argv[0], "+MENU_FOO");
    }

    // ---- tracer pid ----

    #[test]
    fn parse_tracer_pid_cases() {
        assert!(!parse_tracer_pid("Name:\txash\nTracerPid:\t0\nUid:\t1000\n"));
        assert!(parse_tracer_pid("Name:\txash\nTracerPid:\t1234\n"));
        assert!(!parse_tracer_pid("Name:\txash\n")); // нет TracerPid
        assert!(!parse_tracer_pid("TracerPid:\n123\n")); // \n раньше цифры
        assert!(parse_tracer_pid("TracerPid:   42 rest"));
        assert!(!parse_tracer_pid(""));
        // настоящий вызов не падает (на Linux читает /proc/self/status)
        let _ = Sys_DebuggerPresent();
    }

    // ---- find executable ----

    #[test]
    fn find_executable_pure_logic() {
        let only_b = |p: &str| p == "/b/tool";
        assert_eq!(
            find_executable_in_path("tool", Some("/a:/b"), 128, only_b),
            Some("/b/tool".to_string())
        );
        // завершающий слэш уже есть — двойного не добавляем
        assert_eq!(
            find_executable_in_path("tool", Some("/b/"), 128, only_b),
            Some("/b/tool".to_string())
        );
        // пустые сегменты пропускаются
        assert_eq!(
            find_executable_in_path("tool", Some("::/b::"), 128, only_b),
            Some("/b/tool".to_string())
        );
        assert_eq!(find_executable_in_path("tool", Some("/a:/b"), 128, |_| false), None);
        assert_eq!(find_executable_in_path("", Some("/b"), 128, only_b), None);
        assert_eq!(find_executable_in_path("tool", None, 128, only_b), None);
        // строгое `< size`: "/b/tool" = 7 + NUL; при size == 7 не влезает
        assert_eq!(find_executable_in_path("tool", Some("/b"), 7, only_b), None);
        assert_eq!(
            find_executable_in_path("tool", Some("/b"), 8, only_b),
            Some("/b/tool".to_string())
        );
    }

    #[test]
    fn find_executable_real_sh() {
        if std::env::var_os("PATH").is_some() {
            let found = Sys_FindExecutable("sh", 4096).expect("sh должен быть в PATH");
            assert!(found.ends_with("/sh"), "found={found}");
        }
    }

    // ---- strerror / user ----

    #[test]
    fn strerror_table_and_fallback() {
        assert_eq!(sys_strerror(0), "Success");
        assert_eq!(sys_strerror(2), "No such file or directory");
        assert_eq!(sys_strerror(13), "Permission denied");
        assert_eq!(sys_strerror(9999), "Unknown error 9999");
        assert_eq!(sys_strerror(-1), "Unknown error -1");
        let io_err = std::io::Error::from_raw_os_error(32);
        assert_eq!(sys_strerror_from_io_error(&io_err), "Broken pipe");
    }

    #[test]
    fn current_user_fallback_chain() {
        assert_eq!(
            sys_get_current_user_from(|k| match k {
                "USER" => Some("alice".into()),
                _ => None,
            }),
            "alice"
        );
        assert_eq!(
            sys_get_current_user_from(|k| match k {
                "USER" => Some(String::new()),
                "LOGNAME" => Some("bob".into()),
                _ => None,
            }),
            "bob"
        );
        assert_eq!(sys_get_current_user_from(|_| None), "Player");
        assert!(!Sys_GetCurrentUser().is_empty());
    }

    // ---- clipboard / shell helpers ----

    struct FakeClip {
        text: RefCell<String>,
    }
    impl Clipboard for FakeClip {
        fn get_clipboard_text(&self) -> String {
            self.text.borrow().clone()
        }
        fn set_clipboard_text(&self, text: &str) {
            *self.text.borrow_mut() = text.to_string();
        }
    }

    #[test]
    fn clipboard_helpers() {
        let clip = FakeClip {
            text: RefCell::new("x".repeat(2000)),
        };
        assert_eq!(Sys_GetClipboardData(&clip).len(), 1023);
        Sys_SetClipboardData(&clip, b"ab\0cd");
        assert_eq!(*clip.text.borrow(), "ab");
        assert_eq!(clipboard_bytes_to_c_string(b"no-nul"), "no-nul");
        assert_eq!(clipboard_bytes_to_c_string(b""), "");
        assert_eq!(clipboard_bytes_to_c_string(b"\0lead"), "");
    }

    #[test]
    fn update_page_normalization_and_plans() {
        assert_eq!(normalize_update_page(GENERIC_UPDATE_PAGE), XASH_UPDATE_PAGE);
        assert_eq!(normalize_update_page(PLATFORM_UPDATE_PAGE), XASH_UPDATE_PAGE);
        assert_eq!(normalize_update_page("https://example.com"), "https://example.com");

        let plan = sys_linux_open_plan(PLATFORM_UPDATE_PAGE, Some("/usr/bin"), |p| p == "/usr/bin/xdg-open")
            .expect("xdg-open найден фейком");
        #[cfg(not(any(target_os = "macos", target_os = "haiku")))]
        assert_eq!(plan, vec!["/usr/bin/xdg-open".to_string(), XASH_UPDATE_PAGE.to_string()]);
        #[cfg(any(target_os = "macos", target_os = "haiku"))]
        let _ = plan;

        assert_eq!(
            sys_linux_open_plan("https://example.com", Some("/usr/bin"), |_| false),
            None
        );

        assert_eq!(haiku_shell_command("example.com", "/bin/open"), "/bin/open http://example.com &");
        assert_eq!(haiku_shell_command("http://x", "open"), "open http://x &");
    }

    #[test]
    fn shell_execute_with_quit_hook() {
        struct FakeOpener {
            opened: RefCell<Vec<String>>,
        }
        impl ShellOpener for FakeOpener {
            fn open_path(&self, path: &str, parms: &str) {
                self.opened.borrow_mut().push(format!("{path}|{parms}"));
            }
        }
        let opener = FakeOpener { opened: RefCell::new(Vec::new()) };
        let quits = Cell::new(0);
        let quit = || {
            quits.set(quits.get() + 1);
        };
        Sys_ShellExecute(&opener, &quit, GENERIC_UPDATE_PAGE, "-p", false);
        assert_eq!(quits.get(), 0);
        Sys_ShellExecute(&opener, &quit, "https://example.com", "", true);
        assert_eq!(quits.get(), 1);
        assert_eq!(
            *opener.opened.borrow(),
            vec![
                format!("{XASH_UPDATE_PAGE}|-p"),
                "https://example.com|".to_string()
            ]
        );
    }

    // ---- print / msgdev ----

    #[test]
    fn msg_dev_format_levels() {
        assert_eq!(msg_dev_format(0, D_INFO, "hi"), None); // developer < level
        assert_eq!(msg_dev_format(2, D_INFO, "hi"), Some("hi".into()));
        assert_eq!(msg_dev_format(5, D_WARN, "hi"), Some("^3Warning:^7 hi".into()));
        assert_eq!(msg_dev_format(5, D_ERROR, "hi"), Some("^1Error:^7 hi".into()));
        assert_eq!(msg_dev_format(5, D_AICONSOLE, "hi"), Some("hi".into()));
        assert_eq!(msg_dev_format(5, D_NOTE, "hi"), Some("hi".into()));
        assert_eq!(msg_dev_format(99, 99, "hi"), None); // нет ветки в switch
        assert_eq!((D_INFO, D_WARN, D_ERROR, D_AICONSOLE, D_NOTE), (1, 2, 3, 4, 5));
    }

    #[test]
    fn w32con_transform_rules() {
        // обычный текст
        let (b, l) = sys_print_w32con_transform(b"abc");
        assert_eq!((b.as_slice(), l.as_slice()), (b"abc".as_slice(), b"abc".as_slice()));
        // \n -> \r\n в буфере, \n в логе
        let (b, l) = sys_print_w32con_transform(b"a\nb");
        assert_eq!((b.as_slice(), l.as_slice()), (b"a\r\nb".as_slice(), b"a\nb".as_slice()));
        // \r -> только буфер
        let (b, l) = sys_print_w32con_transform(b"a\rb");
        assert_eq!((b.as_slice(), l.as_slice()), (b"a\r\nb".as_slice(), b"ab".as_slice()));
        // \n\r -> один \r\n
        let (b, l) = sys_print_w32con_transform(b"a\n\rb");
        assert_eq!((b.as_slice(), l.as_slice()), (b"a\r\nb".as_slice(), b"a\nb".as_slice()));
        // цвет: в C IsColorString-ветка делает i++ внутри + i++ внизу цикла,
        // поэтому скипаются и '^', и цифра следом (system.c:853-856,862)
        let (b, l) = sys_print_w32con_transform(b"^3hi^");
        assert_eq!((b.as_slice(), l.as_slice()), (b"hi^".as_slice(), b"hi^".as_slice()));
        // псевдографика 29/30/31 (\35 \36 \37): тот же двойной i++ в C, поэтому
        // скипается псевдобайт и следующий за ним символ (сохранённый баг оригинала)
        let (b, l) = sys_print_w32con_transform(&[b'a', 29, b'x', 30, b'y', b'b']);
        assert_eq!((b.as_slice(), l.as_slice()), (b"ab".as_slice(), b"ab".as_slice()));
        // длинное сообщение: берётся хвост в 32767 байт
        let long = vec![b'a'; 40000];
        let (b, l) = sys_print_w32con_transform(&long);
        assert_eq!(b.len(), 32767);
        assert_eq!(l.len(), 32767);
    }

    #[test]
    fn sys_print_orchestration_orders() {
        let hooks = FakeHooks::default();
        Sys_Print(&hooks, false, false, b"hello");
        assert_eq!(hooks.take(), vec!["con:hello", "log:hello", "rcon:hello"]);

        // dedicated: Con_Print пропускается
        Sys_Print(&hooks, true, false, b"hello");
        assert_eq!(hooks.take(), vec!["log:hello", "rcon:hello"]);

        // w32con: logbuf преобразован, wcon получает \r\n-вариант
        Sys_Print(&hooks, false, true, b"a\nb");
        assert_eq!(
            hooks.take(),
            vec!["con:a\nb", "log:a\nb", "wcon:a\r\nb", "rcon:a\nb"]
        );

        // C-строка обрезается на первом NUL
        Sys_Print(&hooks, true, false, b"ab\0cd");
        assert_eq!(hooks.take(), vec!["log:ab", "rcon:ab"]);
    }

    #[test]
    fn msg_and_msgdev_dispatch() {
        let hooks = FakeHooks::default();
        Msg(&hooks, true, false, "direct");
        assert_eq!(hooks.take(), vec!["log:direct", "rcon:direct"]);

        MsgDev(&hooks, 5, true, false, D_WARN, "careful");
        assert_eq!(
            hooks.take(),
            vec!["log:^3Warning:^7 careful", "rcon:^3Warning:^7 careful"]
        );

        // developer ниже уровня — тишина
        MsgDev(&hooks, 0, true, false, D_NOTE, "hidden");
        assert!(hooks.take().is_empty());
    }

    #[test]
    fn msgbox_stderr_format() {
        assert_eq!(BORDER1.len(), 39);
        assert!(BORDER1.starts_with("=====") && BORDER1.ends_with("\n"));
        assert_eq!(MsgBoxKind::Xash.title(), "Xash Error");
        assert_eq!(MsgBoxKind::Host.title(), "Host Error");
        assert_eq!(MsgBoxKind::HostRecursive.title(), "Host Recursive Error");
        assert_eq!(
            MsgBoxKind::Host.format_stderr("boom"),
            format!("{BORDER1}Host Error: boom\n{BORDER1}")
        );
        assert_eq!(sys_assert_failed_text("f.c", 61), "assert failed at f.c:61\n");
    }

    // ---- warn / error / break / quit ----

    #[test]
    fn sys_warn_flow() {
        let hooks = FakeHooks::default();
        let host = SysHostState::default(); // !dedicated, !w32con
        Sys_Warn(&host, &hooks, "oops");
        assert_eq!(
            hooks.take(),
            vec![
                "debugbreak",
                "con:Sys_Warn: oops\n",
                "log:Sys_Warn: oops\n",
                "rcon:Sys_Warn: oops\n",
                "msgbox:Xash Error:oops",
            ]
        );
        // dedicated: никакого диалога
        let host = SysHostState { dedicated: true, ..Default::default() };
        Sys_Warn(&host, &hooks, "oops");
        let ev = hooks.take();
        assert!(!ev.iter().any(|e| e.starts_with("msgbox")), "{ev:?}");
        assert!(!ev.iter().any(|e| e.starts_with("con:")), "{ev:?}");
    }

    #[test]
    fn sys_error_flow_and_guard() {
        let _guard = STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_error_on_exit(false);
        let hooks = FakeHooks::default();
        let mut host = SysHostState {
            developer: 0,
            change_game: true,
            w32con: true,
            ..Default::default()
        };
        let payload = catch_exit(|| Sys_Error(&mut host, &hooks, "fatal"));
        assert_eq!(payload, "exit:1"); // error_on_exit выставлен Sys_Error
        assert_eq!(host.state, HOST_ERR_FATAL);
        assert!(error_on_exit());
        // state уже ERR_FATAL: проверка developer>0 || state!=HOST_FRAME
        // истинна всегда (баг оригинала), поэтому print+msgbox+wait есть
        // даже при developer == 0.
        assert_eq!(
            hooks.take(),
            vec![
                "debugbreak",
                "sleep:200",
                "sv:fatal",
                "hide",
                "wconshow:true",
                "wcondisable",
                "con:fatal",
                "log:fatal",
                "wcon:fatal",
                "rcon:fatal",
                "msgbox:Xash Error:fatal",
                "waitquit",
                "shutdown", // Sys_Quit: Host_Shutdown перед exit(1)
            ]
        );
        // второй вызов — ранний возврат только с debugbreak
        Sys_Error(&mut host, &hooks, "again");
        assert_eq!(hooks.take(), vec!["debugbreak"]);
        set_error_on_exit(false);
    }

    #[test]
    fn sys_break_flow_branches() {
        let _guard = STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_error_on_exit(false);
        let hooks = FakeHooks::default();

        // developer == 0, не dedicated: только show(false) + msgbox
        let mut host = SysHostState { w32con: true, ..Default::default() };
        let payload = catch_exit(|| Sys_Break(&mut host, &hooks, "brk"));
        assert_eq!(payload, "exit:1");
        assert_eq!(
            hooks.take(),
            vec!["debugbreak", "hide", "wconshow:false", "msgbox:Xash Error:brk", "shutdown"]
        );

        // dedicated: print + msgbox + wait, без hide
        let mut host = SysHostState { dedicated: true, w32con: false, ..Default::default() };
        let payload = catch_exit(|| Sys_Break(&mut host, &hooks, "brk2"));
        assert_eq!(payload, "exit:1");
        assert_eq!(
            hooks.take(),
            vec![
                "debugbreak",
                "log:brk2",
                "rcon:brk2",
                "msgbox:Xash Error:brk2",
                "waitquit",
                "shutdown",
            ]
        );
        set_error_on_exit(false);
    }

    #[test]
    fn sys_quit_exit_codes() {
        let _guard = STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let hooks = FakeHooks::default();
        assert_eq!(sys_quit_exit_code(false, false), 0);
        assert_eq!(sys_quit_exit_code(false, true), 1);
        assert_eq!(sys_quit_exit_code(true, false), 127);

        set_error_on_exit(false);
        let host = SysHostState { developer: 1, ..Default::default() };
        let payload = catch_exit(|| Sys_Quit(&host, &hooks));
        assert_eq!(payload, "exit:0");
        let ev = hooks.take();
        assert!(ev.iter().any(|e| e == "log:Shutting down...\n"), "{ev:?}");
        assert_eq!(ev.last().unwrap(), "shutdown");

        let host = SysHostState { crashed: true, developer: 0, ..Default::default() };
        let payload = catch_exit(|| Sys_Quit(&host, &hooks));
        assert_eq!(payload, "exit:127");
        // developer == 0: MsgDev(D_INFO) молчит, только shutdown
        assert_eq!(hooks.take(), vec!["shutdown"]);
        set_error_on_exit(false);
    }

    // ---- DLL ----

    fn sample_dll_info() -> DllInfo {
        DllInfo {
            name: Some("fake.dll".to_string()),
            fcts: vec![
                DllFunctionSlot { name: "pfnA".to_string(), func: sentinel() },
                DllFunctionSlot { name: "pfnB".to_string(), func: sentinel() },
            ],
            crash: false,
            link: std::ptr::null_mut(),
        }
    }

    fn dev_host() -> SysHostState {
        SysHostState { developer: 5, ..Default::default() } // D_NOTE проходит
    }

    #[test]
    fn load_library_success_and_already_loaded() {
        let loader = FakeLoader::new();
        let hooks = FakeHooks::default();
        let mut host = dev_host();
        let mut info = sample_dll_info();
        assert!(sys_load_library(&mut info, &loader, &mut host, &hooks));
        assert_eq!(info.link, sentinel());
        assert!(info.fcts.iter().all(|s| s.func == sentinel()));
        let ev = hooks.take();
        assert!(ev.iter().any(|e| e.ends_with("Sys_LoadLibrary: Loading fake.dll")), "{ev:?}");
        assert!(ev.iter().any(|e| e.ends_with(" - ok\n")), "{ev:?}");

        // уже загружена: loader не дёргается, слоты не обнуляются
        assert!(sys_load_library(&mut info, &loader, &mut host, &hooks));
        assert_eq!(loader.loads.borrow().len(), 1);
        assert!(info.fcts.iter().all(|s| s.func == sentinel()));
    }

    #[test]
    fn load_library_failures() {
        let mut loader = FakeLoader::new();
        let hooks = FakeHooks::default();
        let mut host = dev_host();

        // пустое имя — false без загрузчика
        let mut info = DllInfo { name: Some(String::new()), ..Default::default() };
        assert!(!sys_load_library(&mut info, &loader, &mut host, &hooks));
        assert!(loader.loads.borrow().is_empty());

        // не нашлась библиотека: ошибка через D_ERROR, слоты обнулены
        loader.fail_load = true;
        let mut info = sample_dll_info();
        assert!(!sys_load_library(&mut info, &loader, &mut host, &hooks));
        assert!(info.link.is_null());
        assert!(info.fcts.iter().all(|s| s.func.is_null()));
        let ev = hooks.take();
        assert!(
            ev.iter().any(|e| e.contains("Sys_LoadLibrary: couldn't load fake.dll")),
            "{ev:?}"
        );

        // недостающий экспорт
        loader.fail_load = false;
        loader.missing = vec!["pfnB".to_string()];
        let mut info = sample_dll_info();
        assert!(!sys_load_library(&mut info, &loader, &mut host, &hooks));
        assert!(info.link.is_null()); // sys_free_library в error-пути
        let ev = hooks.take();
        assert!(
            ev.iter().any(|e| e.contains("fake.dll missing or invalid function (pfnB)")),
            "{ev:?}"
        );
        assert_eq!(loader.freed.borrow().len(), 1);
    }

    #[test]
    fn load_library_crash_path_calls_sys_error() {
        let _guard = STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_error_on_exit(false);
        let mut loader = FakeLoader::new();
        loader.fail_load = true;
        let hooks = FakeHooks::default();
        let mut host = dev_host();
        let mut info = sample_dll_info();
        info.crash = true;
        let payload = catch_exit(|| {
            let _ = sys_load_library(&mut info, &loader, &mut host, &hooks);
        });
        assert_eq!(payload, "exit:1"); // Sys_Error -> Sys_Quit
        assert_eq!(host.state, HOST_ERR_FATAL);
        let ev = hooks.take();
        assert!(ev.iter().any(|e| e.starts_with("sv:Sys_LoadLibrary: couldn't load fake.dll")), "{ev:?}");
        set_error_on_exit(false);
    }

    #[test]
    fn free_library_states() {
        let loader = FakeLoader::new();
        let hooks = FakeHooks::default();

        // не загружена
        let mut info = sample_dll_info();
        assert!(!sys_free_library(&mut info, &loader, &dev_host(), &hooks));

        // HOST_CRASHED: придерживаем, линк сохраняется
        let mut info = sample_dll_info();
        info.link = sentinel();
        let mut host = dev_host();
        host.state = HOST_CRASHED;
        assert!(!sys_free_library(&mut info, &loader, &host, &hooks));
        assert_eq!(info.link, sentinel());
        assert!(loader.freed.borrow().is_empty());
        let ev = hooks.take();
        assert!(ev.iter().any(|e| e.contains("hold fake.dll for debugging")), "{ev:?}");

        // обычная выгрузка
        assert!(sys_free_library(&mut info, &loader, &dev_host(), &hooks));
        assert!(info.link.is_null());
        assert_eq!(loader.freed.borrow().len(), 1);
    }

    #[test]
    fn get_proc_address_safe_core() {
        let loader = FakeLoader::new();
        let mut info = sample_dll_info();
        assert!(sys_get_proc_address(&info, &loader, "pfnA").is_null());
        info.link = sentinel();
        assert_eq!(sys_get_proc_address(&info, &loader, "pfnA"), sentinel());
    }

    #[test]
    fn dll_struct_layout_matches_c() {
        let ptr = std::mem::size_of::<*const c_void>();
        assert_eq!(std::mem::size_of::<dllfunc_t>(), 2 * ptr);
        assert_eq!(std::mem::offset_of!(dllfunc_s, func), ptr);
        assert_eq!(std::mem::offset_of!(dll_info_s, fcts), ptr);
        assert_eq!(std::mem::offset_of!(dll_info_s, crash), 2 * ptr);
        // после qboolean (4 байта) — паддинг до выравнивания указателя
        #[cfg(target_pointer_width = "64")]
        assert_eq!(std::mem::offset_of!(dll_info_s, link), 24);
        #[cfg(not(target_pointer_width = "64"))]
        assert_eq!(std::mem::offset_of!(dll_info_s, link), 2 * ptr + 4);
        assert_eq!(std::mem::size_of::<qboolean>(), 4);
        assert_eq!(qboolean::from(true), qboolean::True);
        assert!(!bool::from(qboolean::False));
    }

    #[test]
    fn raw_load_library_wrapper() {
        let loader = FakeLoader::new();
        let hooks = FakeHooks::default();
        let mut host = dev_host();
        let lib_name = b"fake.dll\0";
        let fn_a = b"pfnA\0";
        let mut slot_val: *mut c_void = std::ptr::null_mut();
        let fcts = [
            dllfunc_t {
                name: fn_a.as_ptr() as *const c_char,
                func: &mut slot_val as *mut *mut c_void,
            },
            dllfunc_t { name: std::ptr::null(), func: std::ptr::null_mut() },
        ];
        let mut dll = dll_info_t {
            name: lib_name.as_ptr() as *const c_char,
            fcts: fcts.as_ptr(),
            crash: qboolean::False,
            link: std::ptr::null_mut(),
        };
        let rc = unsafe { Sys_LoadLibrary(&mut dll, &loader, &mut host, &hooks) };
        assert_eq!(rc, qboolean::True);
        assert_eq!(dll.link, sentinel());
        assert_eq!(slot_val, sentinel());

        // NULL dll — false
        let rc = unsafe { Sys_LoadLibrary(std::ptr::null_mut(), &loader, &mut host, &hooks) };
        assert_eq!(rc, qboolean::False);

        let addr = unsafe { Sys_GetProcAddress(&dll, fn_a.as_ptr() as *const c_char, &loader) };
        assert_eq!(addr, sentinel());
        let addr = unsafe { Sys_GetProcAddress(std::ptr::null(), fn_a.as_ptr() as *const c_char, &loader) };
        assert!(addr.is_null());

        let rc = unsafe { Sys_FreeLibrary(&mut dll, &loader, &host, &hooks) };
        assert_eq!(rc, qboolean::True);
        assert!(dll.link.is_null());
    }

    // ---- message pump ----

    // Используется в Sys_SendKeyEvents: скрипт ответов get_message.
    struct FakePump {
        peeks: Cell<usize>,
        gets: Vec<bool>,
        translated: Cell<usize>,
    }
    impl MessagePump for FakePump {
        fn peek_message(&self) -> bool {
            self.peeks.get() < self.gets.len()
        }
        fn get_message(&self) -> bool {
            let i = self.peeks.get();
            self.peeks.set(i + 1);
            self.gets[i]
        }
        fn translate_message(&self) {
            self.translated.set(self.translated.get() + 1);
        }
        fn dispatch_message(&self) {}
        fn quit(&self) {
            panic!("pump-quit");
        }
    }

    // Используется только в Sys_WaitForQuit: peek_remove потребляет «шаги».
    struct FakePumpWait {
        steps: Cell<usize>,
        quit_at: usize,
        sleeps: RefCell<Vec<u32>>,
        translated: Cell<usize>,
    }
    impl MessagePump for FakePumpWait {
        fn peek_remove_message(&self) -> bool {
            let s = self.steps.get();
            if s < self.quit_at {
                self.steps.set(s + 1);
                s % 2 == 0 // чётные шаги — «сообщение», нечётные — сон
            } else {
                false
            }
        }
        fn translate_message(&self) {
            self.translated.set(self.translated.get() + 1);
        }
        fn dispatch_message(&self) {}
        fn last_message_was_quit(&self) -> bool {
            self.steps.get() >= self.quit_at
        }
        fn quit(&self) {
            panic!("pump-quit");
        }
        fn sleep_ms(&self, msec: u32) {
            self.sleeps.borrow_mut().push(msec);
        }
    }

    #[test]
    fn send_key_events_quit_on_get_message_false() {
        let pump = FakePump {
            peeks: Cell::new(0),
            gets: vec![true, false],
            translated: Cell::new(0),
        };
        let result = catch_unwind(AssertUnwindSafe(|| Sys_SendKeyEvents(&pump)));
        assert!(result.is_err()); // pump.quit() паникует
        assert_eq!(pump.translated.get(), 1); // только первое сообщение

        // пустой цикл: peek сразу false — ничего не происходит
        let pump = FakePump {
            peeks: Cell::new(0),
            gets: vec![],
            translated: Cell::new(0),
        };
        Sys_SendKeyEvents(&pump);
        assert_eq!(pump.translated.get(), 0);
    }

    #[test]
    fn wait_for_quit_sleeps_between_messages() {
        let pump = FakePumpWait {
            steps: Cell::new(0),
            quit_at: 5,
            sleeps: RefCell::new(Vec::new()),
            translated: Cell::new(0),
        };
        Sys_WaitForQuit(&pump);
        // шаги 0..4: сообщения на 0,2,4; сон на 1,3 по 20 мс
        assert_eq!(*pump.sleeps.borrow(), vec![20, 20]);
        assert_eq!(pump.translated.get(), 3);
    }

    // ---- REALIZATION (Linux) ----

    #[test]
    fn linux_clock_gettime_monotonic() {
        let a = Sys_DoubleTime();
        let b = Sys_DoubleTime();
        assert!(a >= 0.0 && b >= a, "a={a} b={b}");
    }

    #[test]
    fn strerror_r_beyond_local_table() {
        // 7 (E2BIG) не было в старой локальной таблице — теперь настоящий libc
        assert_eq!(sys_strerror(7), "Argument list too long");
        assert_eq!(sys_strerror(122), "Disk quota exceeded");
        // фолбэк-таблица честно отдаёт Unknown для отсутствующих кодов
        assert_eq!(sys_strerror_table_fallback(7), "Unknown error 7");
    }

    #[test]
    fn posix_loader_real_libm_and_integration() {
        #[cfg(unix)]
        {
            let loader = PosixDynamicLoader;
            assert!(loader.load_library("/nonexistent-w2b059-xyz.so").is_null());
            let handle = loader.load_library("libm.so.6");
            assert!(!handle.is_null(), "dlopen(libm.so.6) failed");
            let sin_addr = loader.get_proc_address(handle, "sin");
            assert!(!sin_addr.is_null());
            assert!(loader.get_proc_address(handle, "definitely_missing_symbol_xyz").is_null());
            assert!(loader.get_proc_address(std::ptr::null_mut(), "sin").is_null());
            type SinFn = unsafe extern "C" fn(f64) -> f64;
            let sin: SinFn = unsafe { std::mem::transmute(sin_addr) };
            assert_eq!(unsafe { sin(0.0) }, 0.0);

            // сквозная интеграция с ядром Sys_LoadLibrary
            let hooks = FakeHooks::default();
            let mut host = dev_host();
            let mut info = DllInfo {
                name: Some("libm.so.6".to_string()),
                fcts: vec![DllFunctionSlot {
                    name: "sin".to_string(),
                    func: std::ptr::null_mut(),
                }],
                crash: false,
                link: std::ptr::null_mut(),
            };
            assert!(sys_load_library(&mut info, &loader, &mut host, &hooks));
            assert!(!info.fcts[0].func.is_null());
            assert!(sys_free_library(&mut info, &loader, &host, &hooks));
            assert!(info.link.is_null());
            loader.free_library(handle);
        }
        #[cfg(not(unix))]
        {
            let _ = PosixDynamicLoader;
        }
    }

    #[test]
    fn linux_shell_opener_runs_and_missing_is_warn_only() {
        // настоящий spawn внешней `true` (форк+exec-аналог), parms игнорируется
        let opener = LinuxShellOpener { command: "true".to_string() };
        opener.open_path("https://example.com", "-ignored-parms");
        let quits = Cell::new(0);
        let quit = || quits.set(quits.get() + 1);
        Sys_ShellExecute(&opener, &quit, GENERIC_UPDATE_PAGE, "", true);
        assert_eq!(quits.get(), 1);
        // отсутствующая утилита: только предупреждение, без паники
        LinuxShellOpener { command: "w2b059-no-such-tool-xyz".to_string() }
            .open_path("https://example.com", "");
    }

    #[test]
    fn subprocess_clipboard_fake_commands_and_null() {
        let dir = std::env::temp_dir().join(format!("w2b059-clip-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("clip.txt");
        let clip = SubprocessClipboard {
            get_cmd: vec!["printf".to_string(), "hello-clip".to_string()],
            set_cmd: vec!["tee".to_string(), target.display().to_string()],
        };
        assert_eq!(clip.get_clipboard_text(), "hello-clip");
        clip.set_clipboard_text("saved-text");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "saved-text");

        let null = NullClipboard;
        assert_eq!(null.get_clipboard_text(), "");
        null.set_clipboard_text("ignored");
        assert_eq!(Sys_GetClipboardData(&null), "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn linux_platform_log_file_input_pipe_and_destroy() {
        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;
            use std::os::unix::net::UnixStream;
            let dir = std::env::temp_dir().join(format!("w2b059-log-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let log_path = dir.join("engine.log");

            let platform = LinuxPlatform {
                minus_log: true,
                developer: 5,
                log_path: log_path.display().to_string(),
                ..Default::default()
            };
            assert_eq!(platform.log_file_no(), -1);
            platform.init_log();
            assert!(platform.log_file_no() >= 0, "fd={}", platform.log_file_no());
            platform.print_log(b"hello\n");
            platform.print_log(b"second");
            platform.destroy_console(); // developer 5 >= D_NOTE
            platform.close_log();
            let content = std::fs::read_to_string(&log_path).unwrap();
            assert!(content.contains("Xash3D FWGS"), "{content}");
            assert!(content.contains("started at"), "{content}");
            assert!(content.contains("hello\n"), "{content}");
            assert!(content.contains("second"), "{content}");
            assert!(content.contains("Sys_DestroyConsole: Exiting!"), "{content}");
            assert!(content.contains("stopped"), "{content}");

            // Sys_Input через настоящую трубу (UnixStream::pair)
            let (mut writer, reader_sock) = UnixStream::pair().unwrap();
            let reader = LinuxPlatform { input_fd: reader_sock.as_raw_fd(), ..Default::default() };
            writer.write_all(b"abc\ndef").unwrap();
            assert_eq!(reader.input(), "abc\n");
            assert_eq!(reader.input(), ""); // "def" ещё без перевода строки
            writer.write_all(b"\n").unwrap();
            assert_eq!(reader.input(), "def\n");
            drop(writer);
            drop(reader_sock);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn linux_hooks_pump_and_platform_defaults_smoke() {
        struct EmptyHooks;
        impl SysHooks for EmptyHooks {}
        let hooks = EmptyHooks;
        hooks.con_print(b"x");
        hooks.rcon_print(b"x");
        hooks.wcon_print(b"x");
        hooks.wcon_show_console(true);
        hooks.wcon_disable_input();
        hooks.hide_window();
        hooks.sv_sys_error("x");
        hooks.host_shutdown();
        hooks.wait_for_quit();
        hooks.show_message_box("Xash Error", "boom"); // stderr-ветка MSGBOX
        hooks.sys_print_log(b"via-default-log\n"); // sys_con.c stdout
        if !Sys_DebuggerPresent() {
            hooks.debugger_break(); // без трейсера — no-op, не int3
        }

        // Linux pump: оба цикла возвращаются сразу
        struct EmptyPump;
        impl MessagePump for EmptyPump {}
        Sys_SendKeyEvents(&EmptyPump);
        Sys_WaitForQuit(&EmptyPump);
        Sys_SendKeyEvents(&LinuxMessagePump);
        Sys_WaitForQuit(&LinuxMessagePump);

        // SysConsolePlatform-дефолты на глобальном LinuxPlatform
        struct EmptyPlatform;
        impl SysConsolePlatform for EmptyPlatform {}
        let p = EmptyPlatform;
        assert_eq!(p.log_file_no(), -1);
        p.print_log(b"via-platform-default\n");
        p.destroy_console(); // developer 0 < D_NOTE — тихо
        assert_eq!(p.check_mmx(), sys_check_mmx());
        assert_eq!(p.check_sse(), sys_check_sse());
        assert!(p.wcon_input().is_empty());
        p.wcon_print(b"x");
        p.wcon_clear();

        // свободные формы лога на том же глобале
        assert_eq!(Sys_LogFileNo(), -1);
        Sys_PrintLog(b"free-printlog\n".as_ptr() as *const c_char);
        Sys_PrintLog(std::ptr::null());
    }

    #[test]
    fn check_mmx_sse_real_cpuid_detection() {
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        {
            assert_eq!(bool::from(Sys_CheckMMX()), std::arch::is_x86_feature_detected!("mmx"));
            assert_eq!(bool::from(Sys_CheckSSE()), std::arch::is_x86_feature_detected!("sse"));
        }
        #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
        {
            assert_eq!(Sys_CheckMMX(), qboolean::False);
            assert_eq!(Sys_CheckSSE(), qboolean::False);
        }
        assert_eq!(sys_check_mmx(), bool::from(Sys_CheckMMX()));
        assert_eq!(sys_check_sse(), bool::from(Sys_CheckSSE()));
    }

    #[test]
    fn crash_handler_setup_and_restore() {
        #[cfg(unix)]
        {
            let _guard = STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let before = crash_handler_pointer(11); // SIGSEGV
            Sys_SetupCrashHandler();
            let during = crash_handler_pointer(11);
            assert_ne!(during, 0);
            assert_ne!(during, before);
            Sys_RestoreCrashHandler();
            assert_eq!(crash_handler_pointer(11), before);
        }
        #[cfg(not(unix))]
        {
            Sys_SetupCrashHandler();
            Sys_RestoreCrashHandler();
        }
    }

    #[test]
    fn wcon_free_functions_are_linux_noop() {
        // con_win.c целиком под XASH_W32CON: на Linux окна нет никогда,
        // Wcon_Init пуст и в C. Все свободные формы — no-op без паники.
        Wcon_Init();
        Wcon_CreateConsole();
        Wcon_ShowConsole(qboolean::True);
        Wcon_ShowConsole(qboolean::False);
        Wcon_Print(std::ptr::null());
        Wcon_DisableInput();
        Wcon_Clear();
        Wcon_DestroyConsole();
        // Пустой ввод окна в C — NULL (con_win.c:415-416).
        assert!(Wcon_Input().is_null());
    }

    #[test]
    fn trait_default_clipboard_is_non_sdl_empty() {
        struct EmptyClipboard;
        impl Clipboard for EmptyClipboard {}
        let clip = EmptyClipboard;
        assert_eq!(clip.get_clipboard_text(), "");
        clip.set_clipboard_text("ignored"); // не-SDL ветка C: ничего
        assert_eq!(Sys_GetClipboardData(&clip), "");
    }

    #[test]
    fn trait_default_loader_is_posix() {
        #[cfg(unix)]
        {
            struct EmptyLoader;
            impl DynamicLoader for EmptyLoader {}
            let loader = EmptyLoader;
            let handle = loader.load_library("libm.so.6");
            assert!(!handle.is_null(), "дефолт трейта должен быть настоящим dlopen");
            assert!(!loader.get_proc_address(handle, "sin").is_null());
            loader.free_library(handle);
        }
        #[cfg(not(unix))]
        {
            struct EmptyLoader;
            impl DynamicLoader for EmptyLoader {}
            let _ = EmptyLoader;
        }
    }
}
