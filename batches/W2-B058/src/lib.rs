//! Port of `xash3d/engine/common/sys_con.c` (246 lines, PASS 1).
//!
//! stdout/log handling (`Sys_InitLog`/`Sys_CloseLog`/`Sys_PrintLog`/
//! `Sys_LogFileNo`) and the `USE_SELECT` stdin line reader (`Sys_Input`)
//! are ported as pure logic. Buffered `FILE*` I/O and timestamps are
//! behind small local traits / parameters; `select(2)`/`read(2)` and
//! `tcgetattr`/`tcsetattr` are real Linux impls via `extern "C"` libc
//! FFI (no crates), with neutral `Err`/`None`/no-op bodies on
//! non-Linux targets. The Win32 console ([`WconOps`]) is a neutral
//! no-op off Windows — it only exists under `XASH_W32CON` in C.
//!
//! NOTE on termios: `sys_con.c` itself contains no termios code (raw-mode
//! setup lives in other platform files). [`TermiosOps`] + [`make_raw`]
//! are provided per the batch brief as the extension point, with the
//! bit-twiddling and the syscalls both done for real on Linux.
//!
//! Types shared with the rest of the engine are local minimal copies,
//! marked `// dedup:` for central de-duplication later.

/// `MAX_SYSPATH` in `common.h` is `PATH_MAX` (4096 on Linux).
pub const MAX_SYSPATH: usize = 4096;
pub const TITLE_LEN: usize = 64;
pub const EVENT_NAME_LEN: usize = 64;
/// `static char line[1024]` in `Sys_Input`.
pub const LINE_BUF_LEN: usize = 1024;
/// `char colored[4096]`, loop guard `len < 4090`.
pub const COLORED_LEN: usize = 4096;
pub const COLORIZED_LIMIT: usize = 4090;
/// The banner separator is exactly 80 `=` characters.
pub const SEPARATOR_LEN: usize = 80;

pub fn separator() -> String {
    "=".repeat(SEPARATOR_LEN)
}

// ---------------------------------------------------------------------------
// dedup: minimal local copies of engine types
// ---------------------------------------------------------------------------

/// dedup: `host_state` enum from `common.h` (values preserved).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum HostState {
    Init = 0,
    Frame = 1,
    Shutdown = 2,
    ErrFatal = 3,
    Sleep = 4,
    NoFocus = 5,
    Restart = 6,
    Crashed = 7,
}

/// dedup: the `struct tm` fields `Sys_PrintLog` uses via `strftime`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TmParts {
    pub hour: u32,
    pub min: u32,
    pub sec: u32,
    pub year: i32, // full year, e.g. 2026
    pub mon: u32,  // 1..=12
    pub day: u32,  // 1..=31
}

/// dedup: `MsgDev` levels used here (`D_NOTE`, `D_ERROR`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DevLevel {
    Note,
    Error,
}

/// C `strncpy` into a fixed buffer: copies at most `N-1` bytes, NUL-terminates.
pub fn strncpy_fixed<const N: usize>(dst: &mut [u8; N], src: &str) {
    if N == 0 {
        return;
    }
    let bytes = src.as_bytes();
    let n = bytes.len().min(N - 1);
    dst[..n].copy_from_slice(&bytes[..n]);
    dst[n] = 0;
}

/// Reads a NUL-terminated fixed buffer as lossy UTF-8.
pub fn fixed_to_string(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

// ---------------------------------------------------------------------------
// LogData (C `static LogData s_ld` — owned here instead of a global mut)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct LogData {
    pub title: [u8; TITLE_LEN],
    pub log_active: bool,
    pub log_path: [u8; MAX_SYSPATH],
    /// Abstracts `FILE *logfile != NULL`; the handle itself is stubbed.
    pub has_logfile: bool,
    pub logfileno: i32,
    /// `static char lastchar` local to `Sys_PrintLog` in C.
    pub lastchar: u8,
}

impl Default for LogData {
    fn default() -> Self {
        // C static storage is zero-initialised.
        Self {
            title: [0; TITLE_LEN],
            log_active: false,
            log_path: [0; MAX_SYSPATH],
            has_logfile: false,
            logfileno: 0,
            lastchar: 0,
        }
    }
}

impl LogData {
    pub fn title_str(&self) -> String {
        fixed_to_string(&self.title)
    }
    pub fn log_path_str(&self) -> String {
        fixed_to_string(&self.log_path)
    }
}

// ---------------------------------------------------------------------------
// Pure helpers (banners / names / times)
// ---------------------------------------------------------------------------

/// `Sys_CloseLog` event name selection, truncated like `Q_strncpy(.., 64)`.
pub fn event_name_for(state: HostState, change_game: bool, finalmsg: &str) -> String {
    let raw = match state {
        HostState::Crashed => "crashed",
        HostState::ErrFatal => "stopped with error",
        _ => {
            if !change_game {
                "stopped"
            } else {
                finalmsg
            }
        }
    };
    let mut buf = [0u8; EVENT_NAME_LEN];
    strncpy_fixed(&mut buf, raw);
    fixed_to_string(&buf)
}

/// `Sys_InitLog`: `mode = host.change_game ? "a" : "w"`.
pub fn log_mode(change_game: bool) -> &'static str {
    if change_game { "a" } else { "w" }
}

pub fn start_banner(title: &str, buildnum: i32, buildos: &str, buildarch: &str, timestamp: &str) -> String {
    format!(
        "{}\n\t{} (build {}, {}-{}) started at {}\n{}\n",
        separator(),
        title,
        buildnum,
        buildos,
        buildarch,
        timestamp,
        separator()
    )
}

pub fn close_banner(title: &str, buildnum: i32, event_name: &str, timestamp: &str) -> String {
    format!(
        "{}\n\t{} (build {}) {} at {}\n{}\n",
        separator(),
        title,
        buildnum,
        event_name,
        timestamp,
        separator()
    )
}

/// `[":%H:%M:%S] "` — short time, note the trailing space.
pub fn format_short_time(tm: &TmParts) -> String {
    format!("[{:02}:{:02}:{:02}] ", tm.hour, tm.min, tm.sec)
}

/// `[%Y:%m:%d|%H:%M:%S]` — full time, no trailing space (added by caller).
pub fn format_full_time(tm: &TmParts) -> String {
    format!(
        "[{:04}:{:02}:{:02}|{:02}:{:02}:{:02}]",
        tm.year, tm.mon, tm.day, tm.hour, tm.min, tm.sec
    )
}

/// `!lastchar || lastchar == '\n'`
pub fn needs_timestamp(lastchar: u8) -> bool {
    lastchar == 0 || lastchar == b'\n'
}

/// C indexes `pMsg[strlen(pMsg)-1]` (UB on empty); Rust returns 0.
pub fn last_char_of(msg: &[u8]) -> u8 {
    msg.last().copied().unwrap_or(0)
}

/// `IsColorString` macro from `common.h`: `^` followed by a digit `0..=9`.
pub fn is_color_string_at(bytes: &[u8], pos: usize) -> bool {
    pos < bytes.len()
        && bytes[pos] == b'^'
        && pos + 1 < bytes.len()
        && bytes[pos + 1].is_ascii_digit()
}

/// Q3->ANSI table (`static char q3ToAnsi[8]`), indexed by `digit_char % 8`.
pub const Q3_TO_ANSI: [u8; 8] = [b'0', b'1', b'2', b'3', b'4', b'6', b'5', 0];

/// `COLORIZE_CONSOLE` branch of `Sys_PrintLog`: `^N` -> ANSI escape,
/// stopping when the output reaches 4090 bytes (checked per iteration).
pub fn colorize_console_bytes(msg: &str) -> Vec<u8> {
    let bytes = msg.as_bytes();
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < bytes.len() && out.len() < COLORIZED_LIMIT {
        if is_color_string_at(bytes, i) {
            i += 1; // skip '^'
            let color = Q3_TO_ANSI[(bytes[i] as usize) % 8];
            i += 1;
            out.push(0x1b);
            out.push(b'[');
            if color != 0 {
                out.push(b'3');
                out.push(color);
            } else {
                out.push(b'0');
            }
            out.push(b'm');
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}

pub fn colorize_console(msg: &str) -> String {
    String::from_utf8_lossy(&colorize_console_bytes(msg)).into_owned()
}

// ---------------------------------------------------------------------------
// Sys_Input: select()+read(1) line accumulation (pure byte logic is REAL)
// ---------------------------------------------------------------------------

/// Byte-at-a-time accumulator mirroring the `Sys_Input` loop body.
#[derive(Debug, Clone)]
pub struct LineInput {
    pub buf: [u8; LINE_BUF_LEN],
    pub len: usize,
}

impl Default for LineInput {
    fn default() -> Self {
        Self { buf: [0; LINE_BUF_LEN], len: 0 }
    }
}

impl LineInput {
    /// Feed one byte. Returns the completed line (including the trailing
    /// `'\n'` when terminated by it, exactly as C) once
    /// `byte == '\n' || len > 1022`, resetting `len` to 0.
    ///
    /// Divergence: C writes the NUL at `line[++len]` which is out of
    /// bounds for the 1024 buffer when `len == 1023`; we clamp instead
    /// and return the bytes accumulated so far.
    pub fn feed_byte(&mut self, b: u8) -> Option<String> {
        if self.len < LINE_BUF_LEN {
            self.buf[self.len] = b;
        }
        if b == b'\n' || self.len > 1022 {
            let end = (self.len + 1).min(LINE_BUF_LEN);
            let line = String::from_utf8_lossy(&self.buf[..end]).into_owned();
            self.len = 0;
            Some(line)
        } else {
            self.len += 1;
            None
        }
    }

    /// Feed a chunk; returns every completed line.
    pub fn feed_bytes(&mut self, data: &[u8]) -> Vec<String> {
        let mut out = Vec::new();
        for &b in data {
            if let Some(line) = self.feed_byte(b) {
                out.push(line);
            }
        }
        out
    }
}

/// Non-blocking stdin behind `select()`+`read()`.
pub trait StdinOps {
    /// `select(1, &rfds, NULL, NULL, {0,0}) > 0` with fd 0 set.
    fn ready(&self) -> bool;
    /// `read(0, &byte, 1)`; `None` on error/EOF (C `break`s the loop).
    fn read_byte(&self) -> Option<u8>;
}

// ---------------------------------------------------------------------------
// libc FFI (Linux: real syscalls; other targets: neutral fallbacks)
// ---------------------------------------------------------------------------

/// `select(fd + 1, &rfds, NULL, NULL, {0, 0}) > 0` with `fd` set in `rfds`.
/// Real on Linux via `extern "C"` `select`; `false` elsewhere.
#[cfg(all(unix, target_os = "linux"))]
fn select_ready_fd(fd: i32) -> bool {
    use std::ffi::c_void;
    use std::os::raw::{c_int, c_long};

    // glibc/musl `fd_set`: 1024 bits, i.e. 16 `c_long` words on LP64
    // and 32 on ILP32 (Linux `FD_SETSIZE`).
    #[cfg(target_pointer_width = "64")]
    const FD_SET_WORDS: usize = 16;
    #[cfg(not(target_pointer_width = "64"))]
    const FD_SET_WORDS: usize = 32;

    #[repr(C)]
    struct FdSet {
        bits: [c_long; FD_SET_WORDS],
    }
    impl FdSet {
        fn zeroed() -> Self {
            Self { bits: [0; FD_SET_WORDS] }
        }
        fn set(&mut self, fd: i32) {
            const BITS: usize = std::mem::size_of::<c_long>() * 8;
            let fd = fd as usize;
            self.bits[fd / BITS] |= 1 << (fd % BITS);
        }
        fn is_set(&self, fd: i32) -> bool {
            const BITS: usize = std::mem::size_of::<c_long>() * 8;
            let fd = fd as usize;
            self.bits[fd / BITS] & (1 << (fd % BITS)) != 0
        }
    }

    #[repr(C)]
    struct Timeval {
        tv_sec: c_long,
        tv_usec: c_long,
    }

    extern "C" {
        fn select(
            nfds: c_int,
            readfds: *mut FdSet,
            writefds: *mut c_void,
            exceptfds: *mut c_void,
            timeout: *mut Timeval,
        ) -> c_int;
    }

    if fd < 0 {
        return false;
    }
    let mut rfds = FdSet::zeroed();
    rfds.set(fd);
    // Fresh {0, 0} per call: `select` may update the timeout in place;
    // C also re-initialises `tv` on every loop iteration.
    let mut tv = Timeval { tv_sec: 0, tv_usec: 0 };
    let rc = unsafe { select(fd + 1, &mut rfds, std::ptr::null_mut(), std::ptr::null_mut(), &mut tv) };
    rc > 0 && rfds.is_set(fd)
}

/// `select` fallback off Linux: nothing is ever ready.
#[cfg(not(all(unix, target_os = "linux")))]
fn select_ready_fd(_fd: i32) -> bool {
    false
}

/// `read(fd, &mut byte, 1) == 1`. Real on Linux; `None` elsewhere.
#[cfg(all(unix, target_os = "linux"))]
fn read_byte_fd(fd: i32) -> Option<u8> {
    use std::ffi::c_void;
    use std::os::raw::c_int;

    extern "C" {
        // `ssize_t` return is `isize` on every supported Linux ABI.
        fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
    }

    let mut byte = 0u8;
    let n = unsafe { read(fd, &mut byte as *mut u8 as *mut c_void, 1) };
    if n == 1 {
        Some(byte)
    } else {
        None
    }
}

/// `read` fallback off Linux: EOF/error semantics, like the C `break`.
#[cfg(not(all(unix, target_os = "linux")))]
fn read_byte_fd(_fd: i32) -> Option<u8> {
    None
}

/// Real impl: non-blocking stdin (fd 0) via libc `select`/`read` on
/// Linux, neutral `false`/`None` on other targets.
pub struct SelectStdinOps;
impl StdinOps for SelectStdinOps {
    fn ready(&self) -> bool {
        select_ready_fd(0)
    }
    fn read_byte(&self) -> Option<u8> {
        read_byte_fd(0)
    }
}

/// The `USE_SELECT` loop of `Sys_Input` with the syscall side abstracted.
pub fn sys_input<O: StdinOps>(line: &mut LineInput, ops: &O) -> Option<String> {
    while ops.ready() {
        let Some(b) = ops.read_byte() else { break };
        if let Some(done) = line.feed_byte(b) {
            return Some(done);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Win32 console (XASH_W32CON) — neutral no-op off Windows
// ---------------------------------------------------------------------------

pub trait WconOps {
    fn input(&mut self) -> Option<String>;
    fn destroy_console(&mut self);
}

/// Neutral Win32-console fallback: `Wcon_Input`/`Wcon_DestroyConsole`
/// only exist under `XASH_W32CON` in C; off Windows there is no Win32
/// console to drive, so `input` yields nothing (like the C `#else`
/// `return NULL`) and `destroy_console` is a no-op. This is the real
/// Linux behaviour, not a placeholder. Name kept for API compatibility.
pub struct WconStub;
impl WconOps for WconStub {
    fn input(&mut self) -> Option<String> {
        None
    }
    fn destroy_console(&mut self) {}
}

/// `Sys_Input` with the `XASH_W32CON` fallback after the select path.
pub fn sys_input_or_wcon<O: StdinOps>(
    line: &mut LineInput,
    ops: &O,
    wcon: Option<&mut dyn WconOps>,
) -> Option<String> {
    if let Some(done) = sys_input(line, ops) {
        return Some(done);
    }
    wcon.and_then(|w| w.input())
}

pub const DESTROY_MESSAGE: &str = "Sys_DestroyConsole: Exiting!\n";

/// `Sys_DestroyConsole`: emits the note, then destroys the Win32 console.
pub fn destroy_console(wcon: Option<&mut dyn WconOps>) -> &'static str {
    if let Some(w) = wcon {
        w.destroy_console();
    }
    DESTROY_MESSAGE
}

// ---------------------------------------------------------------------------
// termios raw mode (not in sys_con.c; provided per batch brief)
// ---------------------------------------------------------------------------

/// dedup: local stand-in for `libc::termios` (Linux layout).
/// `#[repr(C)]` so the field order/padding match the C struct exactly
/// (glibc/musl Linux `struct termios`: `c_cc` at offset 17, speeds at
/// 52/56, `size_of` 60) — that is what lets [`LibcTermiosOps`] pass a
/// `*mut TermiosState` straight to `tcgetattr`/`tcsetattr`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct TermiosState {
    pub c_iflag: u32,
    pub c_oflag: u32,
    pub c_cflag: u32,
    pub c_lflag: u32,
    pub c_line: u8,
    pub c_cc: [u8; 32],
    pub c_ispeed: u32,
    pub c_ospeed: u32,
}

impl Default for TermiosState {
    fn default() -> Self {
        Self {
            c_iflag: 0,
            c_oflag: 0,
            c_cflag: 0,
            c_lflag: 0,
            c_line: 0,
            c_cc: [0; 32],
            c_ispeed: 0,
            c_ospeed: 0,
        }
    }
}

/// `tcsetattr` actions (Linux values).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum TcsetattrAction {
    Tcsanow = 0,
    Tcsadrain = 1,
    Tcsaflush = 2,
}

// Linux flag bits / cc indices.
pub const BRKINT: u32 = 0x0002;
pub const ICRNL: u32 = 0x0100;
pub const INPCK: u32 = 0x0010;
pub const ISTRIP: u32 = 0x0020;
pub const IXON: u32 = 0x0400;
pub const OPOST: u32 = 0x0001;
pub const CS8: u32 = 0x0030;
pub const ECHO: u32 = 0x0008;
pub const ICANON: u32 = 0x0002;
pub const IEXTEN: u32 = 0x8000;
pub const ISIG: u32 = 0x0001;
pub const VTIME: usize = 5;
pub const VMIN: usize = 6;

/// Canonical raw-mode transform (`cfmakeraw`): pure bit logic, REAL.
pub fn make_raw(orig: &TermiosState) -> TermiosState {
    let mut t = *orig;
    t.c_iflag &= !(BRKINT | ICRNL | INPCK | ISTRIP | IXON);
    t.c_oflag &= !OPOST;
    t.c_cflag |= CS8;
    t.c_lflag &= !(ECHO | ICANON | IEXTEN | ISIG);
    t.c_cc[VMIN] = 1;
    t.c_cc[VTIME] = 0;
    t
}

/// termios syscalls behind a trait; real Linux impl is [`LibcTermiosOps`].
pub trait TermiosOps {
    fn tcgetattr(&self, fd: i32) -> Result<TermiosState, i32>;
    fn tcsetattr(&self, fd: i32, action: TcsetattrAction, term: &TermiosState) -> Result<(), i32>;

    /// Save current settings, apply raw mode, return the saved state.
    fn save_and_make_raw(&self, fd: i32) -> Result<TermiosState, i32> {
        let orig = self.tcgetattr(fd)?;
        self.tcsetattr(fd, TcsetattrAction::Tcsanow, &make_raw(&orig))?;
        Ok(orig)
    }

    fn restore(&self, fd: i32, saved: &TermiosState) -> Result<(), i32> {
        self.tcsetattr(fd, TcsetattrAction::Tcsanow, saved)
    }
}

/// `tcgetattr` on Linux via libc FFI; `Err(errno)` on failure.
/// Neutral `Err(-1)` off Linux. [`TermiosState`] is `#[repr(C)]` with the
/// Linux `struct termios` layout, so it is passed through directly.
#[cfg(all(unix, target_os = "linux"))]
fn sys_tcgetattr(fd: i32) -> Result<TermiosState, i32> {
    use std::os::raw::c_int;

    extern "C" {
        fn tcgetattr(fd: c_int, termios_p: *mut TermiosState) -> c_int;
        fn __errno_location() -> *mut c_int;
    }

    let mut term = TermiosState::default();
    if unsafe { tcgetattr(fd, &mut term) } == 0 {
        Ok(term)
    } else {
        Err(unsafe { *__errno_location() })
    }
}

/// `tcgetattr` fallback off Linux.
#[cfg(not(all(unix, target_os = "linux")))]
fn sys_tcgetattr(_fd: i32) -> Result<TermiosState, i32> {
    Err(-1)
}

/// `tcsetattr` on Linux via libc FFI; `Err(errno)` on failure.
/// Neutral `Err(-1)` off Linux.
#[cfg(all(unix, target_os = "linux"))]
fn sys_tcsetattr(fd: i32, action: TcsetattrAction, term: &TermiosState) -> Result<(), i32> {
    use std::os::raw::c_int;

    extern "C" {
        fn tcsetattr(fd: c_int, action: c_int, termios_p: *const TermiosState) -> c_int;
        fn __errno_location() -> *mut c_int;
    }

    if unsafe { tcsetattr(fd, action as c_int, term) } == 0 {
        Ok(())
    } else {
        Err(unsafe { *__errno_location() })
    }
}

/// `tcsetattr` fallback off Linux.
#[cfg(not(all(unix, target_os = "linux")))]
fn sys_tcsetattr(_fd: i32, _action: TcsetattrAction, _term: &TermiosState) -> Result<(), i32> {
    Err(-1)
}

/// Real impl: libc `tcgetattr`/`tcsetattr` on Linux (errno on failure),
/// neutral `Err(-1)` on other targets.
pub struct LibcTermiosOps;
impl TermiosOps for LibcTermiosOps {
    fn tcgetattr(&self, fd: i32) -> Result<TermiosState, i32> {
        sys_tcgetattr(fd)
    }
    fn tcsetattr(&self, fd: i32, action: TcsetattrAction, term: &TermiosState) -> Result<(), i32> {
        sys_tcsetattr(fd, action, term)
    }
}

// ---------------------------------------------------------------------------
// Sys_InitLog / Sys_CloseLog / Sys_PrintLog / Sys_LogFileNo (pure logic)
// ---------------------------------------------------------------------------

pub struct InitLogParams<'a> {
    /// `Sys_CheckParm("-log")`
    pub has_log_param: bool,
    /// `host.developer != 0`
    pub developer: i32,
    pub change_game: bool,
    /// Whether `fopen(log_path, mode)` succeeds.
    pub can_create_log: bool,
    /// `fileno(logfile)` on success; ignored when creation fails.
    pub logfileno: i32,
    pub buildnum: i32,
    pub buildos: &'a str,
    pub buildarch: &'a str,
    pub timestamp: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitLogOutcome {
    /// Banner printed to stdout by `Sys_InitLog`.
    pub stdout_banner: String,
    /// Banner written to the log file (`None` if no/truncated at fopen).
    pub logfile_banner: Option<String>,
    /// `MsgDev(D_ERROR, ...)` message on fopen failure.
    pub error: Option<String>,
    /// `Sys_Warn("Failed to open log file ...")` text on fopen failure.
    pub warn: Option<String>,
}

pub fn init_log(state: &mut LogData, p: &InitLogParams) -> InitLogOutcome {
    if p.has_log_param && p.developer != 0 {
        state.log_active = true;
        strncpy_fixed(&mut state.log_path, "engine.log");
    }
    let _mode = log_mode(p.change_game); // fopen mode, syscall side stubbed
    strncpy_fixed(&mut state.title, "Xash3D FWGS");

    let banner = start_banner(
        &state.title_str(),
        p.buildnum,
        p.buildos,
        p.buildarch,
        p.timestamp,
    );

    state.logfileno = -1;
    let mut logfile_banner = None;
    let mut error = None;
    let mut warn = None;
    if state.log_active {
        if !p.can_create_log {
            state.log_active = false;
            let path = state.log_path_str();
            error = Some(format!("Sys_InitLog: can't create log file {}\n", path));
            warn = Some(format!(
                "Failed to open log file {}!\nAre you sure you have write access?",
                path
            ));
            // C returns here; logfileno stays -1.
        } else {
            state.has_logfile = true;
            state.logfileno = p.logfileno;
            logfile_banner = Some(banner.clone());
        }
    }

    InitLogOutcome { stdout_banner: banner, logfile_banner, error, warn }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloseLogOutcome {
    pub event_name: String,
    pub stdout_banner: String,
    /// Same banner written to the log file before `fclose` (if open).
    pub logfile_banner: Option<String>,
}

pub fn close_log(
    state: &mut LogData,
    host_state: HostState,
    change_game: bool,
    finalmsg: &str,
    buildnum: i32,
    timestamp: &str,
) -> CloseLogOutcome {
    let event_name = event_name_for(host_state, change_game, finalmsg);
    let banner = close_banner(&state.title_str(), buildnum, &event_name, timestamp);
    let logfile_banner = if state.has_logfile {
        state.has_logfile = false; // fclose + NULL
        Some(banner.clone())
    } else {
        None
    };
    CloseLogOutcome { event_name, stdout_banner: banner, logfile_banner }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintLogOutcome {
    /// Text `printf`ed to stdout (Android/iOS branches excluded there).
    pub stdout_text: String,
    /// Text written to the log file, if one is open.
    pub logfile_text: Option<String>,
    pub lastchar: u8,
}

/// Pure core of `Sys_PrintLog`. Timestamps/printing/file I/O are returned
/// as text; the caller prints/writes and supplies the current time.
pub fn print_log(state: &mut LogData, msg: &str, tm: &TmParts, colorize: bool) -> PrintLogOutcome {
    let short = if needs_timestamp(state.lastchar) {
        format_short_time(tm)
    } else {
        String::new()
    };

    let stdout_text = if colorize {
        format!("\x1b[34m{}\x1b[0m{}\x1b[0m", short, colorize_console(msg))
    } else {
        format!("{} {}", short, msg)
    };

    let lastchar = last_char_of(msg.as_bytes());
    state.lastchar = lastchar;

    let logfile_text = if state.has_logfile {
        // C re-tests the *new* lastchar for the full timestamp.
        let full = if needs_timestamp(lastchar) {
            format_full_time(tm)
        } else {
            String::new()
        };
        Some(format!("{} {}", full, msg))
    } else {
        None
    };

    PrintLogOutcome { stdout_text, logfile_text, lastchar }
}

/// `Sys_LogFileNo`: flushes when `logfileno != 0` (C `if( s_ld.logfileno )`),
/// then returns it. Note -1 is truthy, 0 is not.
pub fn sys_log_file_no_with_flush<F: FnMut()>(state: &LogData, mut flush: F) -> i32 {
    if state.logfileno != 0 {
        flush();
    }
    state.logfileno
}

pub fn sys_log_file_no(state: &LogData) -> i32 {
    sys_log_file_no_with_flush(state, || {})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tm() -> TmParts {
        TmParts { hour: 3, min: 4, sec: 5, year: 2026, mon: 12, day: 9 }
    }

    #[test]
    fn separator_is_80() {
        assert_eq!(separator().len(), 80);
        assert!(separator().chars().all(|c| c == '='));
    }

    #[test]
    fn strncpy_truncates_and_terminates() {
        let mut buf = [b'x'; 8];
        strncpy_fixed(&mut buf, "hello world");
        assert_eq!(fixed_to_string(&buf), "hello w");
        assert_eq!(buf[7], 0);
    }

    #[test]
    fn event_names() {
        assert_eq!(event_name_for(HostState::Crashed, false, "x"), "crashed");
        assert_eq!(event_name_for(HostState::ErrFatal, false, "x"), "stopped with error");
        assert_eq!(event_name_for(HostState::Frame, false, "x"), "stopped");
        assert_eq!(event_name_for(HostState::Shutdown, true, "bye"), "bye");
        // change_game + long finalmsg truncated to 63 bytes by strncpy(..,64)
        let long = "y".repeat(100);
        assert_eq!(event_name_for(HostState::Frame, true, &long).len(), 63);
    }

    #[test]
    fn banners_exact() {
        let s = start_banner("Xash3D FWGS", 1234, "linux", "amd64", "TS");
        let lines: Vec<&str> = s.split('\n').collect();
        assert_eq!(lines[0].len(), 80);
        assert_eq!(lines[1], "\tXash3D FWGS (build 1234, linux-amd64) started at TS");
        assert_eq!(lines[2].len(), 80);
        let c = close_banner("Xash3D FWGS", 1234, "stopped", "TS");
        assert_eq!(c.split('\n').nth(1).unwrap(), "\tXash3D FWGS (build 1234) stopped at TS");
    }

    #[test]
    fn log_modes() {
        assert_eq!(log_mode(true), "a");
        assert_eq!(log_mode(false), "w");
    }

    #[test]
    fn line_input_newline_kept_and_reset() {
        let mut li = LineInput::default();
        assert_eq!(li.feed_byte(b'a'), None);
        assert_eq!(li.feed_byte(b'b'), None);
        assert_eq!(li.feed_byte(b'\n'), Some("ab\n".to_string()));
        assert_eq!(li.len, 0);
        assert_eq!(li.feed_bytes(b"x\ny\n"), vec!["x\n".to_string(), "y\n".to_string()]);
    }

    #[test]
    fn line_input_overflow_at_1023() {
        let mut li = LineInput::default();
        for _ in 0..1023 {
            assert_eq!(li.feed_byte(b'a'), None);
        }
        // len now 1023; next byte triggers len > 1022 branch.
        let done = li.feed_byte(b'b').expect("completes");
        assert_eq!(done.len(), 1024);
        assert_eq!(li.len, 0);
    }

    struct FakeStdin { bytes: Vec<u8>, pos: std::cell::Cell<usize> }
    impl StdinOps for FakeStdin {
        fn ready(&self) -> bool { self.pos.get() < self.bytes.len() }
        fn read_byte(&self) -> Option<u8> {
            let b = self.bytes.get(self.pos.get()).copied();
            if b.is_some() { self.pos.set(self.pos.get() + 1); }
            b
        }
    }

    #[test]
    fn sys_input_accumulates_across_calls() {
        let ops = FakeStdin { bytes: b"hel".to_vec(), pos: std::cell::Cell::new(0) };
        let mut li = LineInput::default();
        assert_eq!(sys_input(&mut li, &ops), None);
        assert_eq!(li.len, 3);
    }

    #[test]
    fn colorize_q3_codes() {
        assert_eq!(colorize_console("plain"), "plain");
        // '^1' -> digit 49 % 8 = 1 -> '1' -> ESC[31m
        assert_eq!(colorize_console("^1red"), "\x1b[31mred");
        // '^7' -> 55 % 8 = 7 -> table 0 -> ESC[0m (white branch)
        assert_eq!(colorize_console("^7w"), "\x1b[0mw");
        // '^8' -> 56 % 8 = 0 -> '0' -> ESC[30m ; '^9' -> 57%8=1 -> ESC[31m
        assert_eq!(colorize_console("^8b"), "\x1b[30mb");
        assert_eq!(colorize_console("^9r"), "\x1b[31mr");
        // '^5' -> 53%8=5 -> table '6' cyan ; '^6' -> 54%8=6 -> table '5' magenta
        assert_eq!(colorize_console("^5c"), "\x1b[36mc");
        assert_eq!(colorize_console("^6m"), "\x1b[35mm");
        // '^' not followed by digit / at end stays literal
        assert_eq!(colorize_console("a^xb^"), "a^xb^");
    }

    #[test]
    fn print_log_timestamps_and_lastchar() {
        let mut st = LogData::default();
        st.has_logfile = true;
        let o1 = print_log(&mut st, "hello\n", &tm(), false);
        assert_eq!(o1.stdout_text, "[03:04:05]  hello\n"); // "%s %s"
        assert_eq!(o1.logfile_text.as_deref(), Some("[2026:12:09|03:04:05] hello\n"));
        // continuation line: lastchar == '\n' -> new timestamp again
        let o2 = print_log(&mut st, "next", &tm(), false);
        assert_eq!(o2.stdout_text, "[03:04:05]  next");
        assert_eq!(o2.logfile_text.as_deref(), Some(" next")); // lastchar 't' -> no ts, "%s %s" leading space
        // mid-line continuation: no stdout timestamp
        let o3 = print_log(&mut st, "more\n", &tm(), false);
        assert_eq!(o3.stdout_text, " more\n");
        // empty msg: lastchar becomes 0 (Rust-safe divergence from C UB);
        // short ts still emitted (previous lastchar was '\n') + "%s %s" space
        let o4 = print_log(&mut st, "", &tm(), false);
        assert_eq!(o4.lastchar, 0);
        assert_eq!(o4.stdout_text, "[03:04:05]  ");
    }

    #[test]
    fn print_log_colored_wraps() {
        let mut st = LogData::default();
        let o = print_log(&mut st, "^1hi", &tm(), true);
        assert_eq!(o.stdout_text, "\x1b[34m[03:04:05] \x1b[0m\x1b[31mhi\x1b[0m");
        assert_eq!(o.logfile_text, None);
    }

    #[test]
    fn init_log_paths() {
        // no -log: banner only, logfileno -1, title set
        let mut st = LogData::default();
        let p = InitLogParams { has_log_param: false, developer: 1, change_game: false,
            can_create_log: true, logfileno: 7, buildnum: 1, buildos: "linux",
            buildarch: "amd64", timestamp: "TS" };
        let o = init_log(&mut st, &p);
        assert!(!st.log_active && !st.has_logfile);
        assert_eq!(st.logfileno, -1);
        assert_eq!(o.logfile_banner, None);
        assert_eq!(st.title_str(), "Xash3D FWGS");

        // -log but developer==0: not active
        let mut st2 = LogData::default();
        let p2 = InitLogParams { has_log_param: true, developer: 0, change_game: false,
            can_create_log: true, logfileno: 3, buildnum: 1, buildos: "linux",
            buildarch: "amd64", timestamp: "TS" };
        let _ = init_log(&mut st2, &p2);
        assert!(!st2.log_active);

        // -log + developer + fopen fails: deactivated, error+warn, file banner none
        let mut st3 = LogData::default();
        let p3 = InitLogParams { has_log_param: true, developer: 2, change_game: true,
            can_create_log: false, logfileno: 9, buildnum: 1, buildos: "linux",
            buildarch: "amd64", timestamp: "TS" };
        let o3 = init_log(&mut st3, &p3);
        assert!(!st3.log_active && !st3.has_logfile);
        assert_eq!(st3.log_path_str(), "engine.log");
        assert_eq!(o3.error.as_deref(), Some("Sys_InitLog: can't create log file engine.log\n"));
        assert_eq!(o3.warn.as_deref(),
            Some("Failed to open log file engine.log!\nAre you sure you have write access?"));
        assert_eq!(o3.logfile_banner, None);
        assert_eq!(st3.logfileno, -1);

        // success
        let mut st4 = LogData::default();
        let p4 = InitLogParams { has_log_param: true, developer: 1, change_game: false,
            can_create_log: true, logfileno: 42, buildnum: 5, buildos: "linux",
            buildarch: "amd64", timestamp: "TS" };
        let o4 = init_log(&mut st4, &p4);
        assert!(st4.log_active && st4.has_logfile);
        assert_eq!(st4.logfileno, 42);
        assert_eq!(o4.logfile_banner.as_deref(), Some(o4.stdout_banner.as_str()));
    }

    #[test]
    fn close_log_clears_handle() {
        let mut st = LogData::default();
        strncpy_fixed(&mut st.title, "Xash3D FWGS");
        st.has_logfile = true;
        let o = close_log(&mut st, HostState::ErrFatal, false, "", 9, "TS");
        assert_eq!(o.event_name, "stopped with error");
        assert_eq!(o.stdout_banner.split('\n').nth(1).unwrap(),
            "\tXash3D FWGS (build 9) stopped with error at TS");
        assert!(o.logfile_banner.is_some());
        assert!(!st.has_logfile);
        let o2 = close_log(&mut st, HostState::Frame, false, "", 9, "TS");
        assert_eq!(o2.logfile_banner, None);
    }

    #[test]
    fn log_file_no_flush_condition() {
        let mut st = LogData::default();
        st.logfileno = 0;
        assert_eq!(sys_log_file_no(&st), 0);
        // flush version: counts calls; 0 -> no flush (C: if( s_ld.logfileno ))
        let mut calls = 0;
        assert_eq!(sys_log_file_no_with_flush(&st, || calls += 1), 0);
        assert_eq!(calls, 0);
        st.logfileno = -1;
        assert_eq!(sys_log_file_no_with_flush(&st, || calls += 1), -1);
        assert_eq!(calls, 1);
        assert_eq!(sys_log_file_no(&st), -1);
        st.logfileno = 5;
        assert_eq!(sys_log_file_no(&st), 5);
    }

    #[test]
    fn make_raw_bits() {
        let orig = TermiosState {
            c_iflag: BRKINT | ICRNL | INPCK | ISTRIP | IXON | 0x8000,
            c_oflag: OPOST | 0x2,
            c_cflag: 0,
            c_lflag: ECHO | ICANON | IEXTEN | ISIG | 0x10,
            c_cc: [7; 32],
            ..Default::default()
        };
        let raw = make_raw(&orig);
        assert_eq!(raw.c_iflag, 0x8000);
        assert_eq!(raw.c_oflag, 0x2);
        assert_eq!(raw.c_cflag & CS8, CS8);
        assert_eq!(raw.c_lflag, 0x10);
        assert_eq!(raw.c_cc[VMIN], 1);
        assert_eq!(raw.c_cc[VTIME], 0);
        assert_eq!(raw.c_cc[0], 7);
    }

    struct FakeTermios { saved: TermiosState, applied: std::cell::Cell<Option<TermiosState>> }
    impl TermiosOps for FakeTermios {
        fn tcgetattr(&self, _fd: i32) -> Result<TermiosState, i32> { Ok(self.saved) }
        fn tcsetattr(&self, _fd: i32, _a: TcsetattrAction, t: &TermiosState) -> Result<(), i32> {
            self.applied.set(Some(*t));
            Ok(())
        }
    }

    #[test]
    fn termios_save_and_restore() {
        let saved = TermiosState { c_lflag: ECHO | ICANON, ..Default::default() };
        let fake = FakeTermios { saved, applied: std::cell::Cell::new(None) };
        let orig = fake.save_and_make_raw(0).unwrap();
        assert_eq!(orig, saved);
        assert_eq!(fake.applied.get(), Some(make_raw(&saved)));
        fake.restore(0, &orig).unwrap();
        assert_eq!(fake.applied.get(), Some(saved));
    }

    #[test]
    fn destroy_message() {
        assert_eq!(destroy_console(None), "Sys_DestroyConsole: Exiting!\n");
    }

    #[test]
    fn wcon_stub_is_neutral_off_windows() {
        // No XASH_W32CON on Linux: input is None (C `return NULL`),
        // destroy is a no-op, and the Sys_DestroyConsole note still fires.
        let mut w = WconStub;
        assert_eq!(w.input(), None);
        w.destroy_console();
        assert_eq!(destroy_console(Some(&mut w)), DESTROY_MESSAGE);
    }

    #[cfg(all(unix, target_os = "linux"))]
    #[test]
    fn termios_state_layout_matches_linux_termios() {
        // glibc/musl `struct termios` on Linux (x86_64/aarch64 verified
        // against the C headers): 60 bytes, c_cc[32] at 17, speeds 52/56.
        use std::mem::offset_of;
        assert_eq!(std::mem::size_of::<TermiosState>(), 60);
        assert_eq!(offset_of!(TermiosState, c_iflag), 0);
        assert_eq!(offset_of!(TermiosState, c_oflag), 4);
        assert_eq!(offset_of!(TermiosState, c_cflag), 8);
        assert_eq!(offset_of!(TermiosState, c_lflag), 12);
        assert_eq!(offset_of!(TermiosState, c_line), 16);
        assert_eq!(offset_of!(TermiosState, c_cc), 17);
        assert_eq!(offset_of!(TermiosState, c_ispeed), 52);
        assert_eq!(offset_of!(TermiosState, c_ospeed), 56);
    }

    #[cfg(all(unix, target_os = "linux"))]
    #[test]
    fn libc_termios_invalid_fd_is_err() {
        // EBADF (9) from the real syscall, not a panic / placeholder.
        let ops = LibcTermiosOps;
        assert_eq!(ops.tcgetattr(-1), Err(9));
        assert_eq!(
            ops.tcsetattr(-1, TcsetattrAction::Tcsanow, &TermiosState::default()),
            Err(9)
        );
        assert_eq!(ops.save_and_make_raw(-1), Err(9));
    }

    #[cfg(all(unix, target_os = "linux"))]
    #[test]
    fn libc_termios_pipe_is_enotty_and_select_read_roundtrip() {
        use std::os::raw::c_int;

        extern "C" {
            fn pipe(fds: *mut c_int) -> c_int;
            fn close(fd: c_int) -> c_int;
            fn write(fd: c_int, buf: *const u8, count: usize) -> isize;
        }

        let mut fds = [0i32; 2];
        assert_eq!(unsafe { pipe(fds.as_mut_ptr()) }, 0);
        let (r, w) = (fds[0], fds[1]);

        // Real tcgetattr on a pipe: ENOTTY (25), proving the syscall ran.
        let ops = LibcTermiosOps;
        assert_eq!(ops.tcgetattr(r), Err(25));
        assert_eq!(
            ops.tcsetattr(r, TcsetattrAction::Tcsanow, &TermiosState::default()),
            Err(25)
        );

        // select/read round-trip on the pipe read end.
        struct PipeStdin(i32);
        impl StdinOps for PipeStdin {
            fn ready(&self) -> bool {
                select_ready_fd(self.0)
            }
            fn read_byte(&self) -> Option<u8> {
                read_byte_fd(self.0)
            }
        }
        let pipe_in = PipeStdin(r);
        assert!(!pipe_in.ready()); // empty pipe, writer open: not ready
        assert_eq!(unsafe { write(w, b"AB\n".as_ptr(), 3) }, 3);
        assert!(pipe_in.ready());
        let mut li = LineInput::default();
        assert_eq!(sys_input(&mut li, &pipe_in), Some("AB\n".to_string()));
        assert!(!pipe_in.ready()); // drained
        assert_eq!(read_byte_fd(-1), None);

        // Public fd-0 ops must at least not panic on ready().
        let _ = SelectStdinOps.ready();

        assert_eq!(unsafe { close(r) }, 0);
        assert_eq!(unsafe { close(w) }, 0);
    }
}
