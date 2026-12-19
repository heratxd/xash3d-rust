//! Порт `engine/platform/win32/con_win.c` (PASS 1): Win32 dedicated/developer console.
//!
//! # Граница порта
//! Весь файл в оригинале под `#ifdef XASH_W32CON` — это чисто Windows-путь
//! (`HWND`, `SendMessage`, `CreateWindowEx`, ...). На Linux-таргете этот бэкенд
//! НЕ собирается и заменяется SDL/терминальным аналогом; здесь вся Win32-часть
//! вынесена за локальный [`WinConBackend`] с нейтральными дефолтами, а чистая
//! логика строки ввода (submit/history/`Wcon_Input`/overflow-порог печати/
//! раскладка окна) реализована по-настоящему и покрыта тестами с фейковым
//! бэкендом. REALIZATION (Linux): [`PosixConBackend`] реализует трейт на
//! termios raw-mode + POSIX FFI (`tcgetattr`/`tcsetattr`/`read`/`write`/`isatty`);
//! оконные Win32-методы завершаются записанной unsupported-ошибкой и нейтральным
//! возвратом, их сигнатуры под Windows лежат в `win32_ffi` (`#[cfg(windows)]`).
//!
//! Глобальный `static WinConData s_wcd` заменён инстансом [`WinConData<B>`];
//! регистрацию глобали делает движковый клей PASS 2.

/// Имя оконного класса: `#define SYSCONSOLE "XashConsole"`.
pub const SYSCONSOLE: &str = "XashConsole";
/// `#define COMMAND_HISTORY 64` — системная консоль держит больше команд, чем игровая.
pub const COMMAND_HISTORY: usize = 64;

/// DEDUP(common): `typedef char string[MAX_STRING]`, MAX_STRING = 256 (common.h).
pub const MAX_STRING: usize = 256;
/// `char title[64]` в `WinConData` (+ NUL).
pub const TITLE_LEN: usize = 64;

// Идентификаторы контролов (C #define).
pub const SUBMIT_ID: usize = 1;
pub const QUIT_ON_ESCAPE_ID: usize = 2;
pub const EDIT_ID: usize = 110;
pub const INPUT_ID: usize = 109;
pub const IDI_ICON1: usize = 101;

/// Размер буфера ввода в обработчиках (`char inputBuffer[1024]`).
pub const INPUT_BUFFER_LEN: usize = 1024;
/// Порог переполнения буфера вывода в `Wcon_Print`: `outLen >= 0x7fff`.
pub const OUT_LEN_LIMIT: usize = 0x7fff;

// --- Win32-сообщения / клавиши / команды (значения winuser.h) ----------------
pub const WM_CREATE: u32 = 0x0001;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_ACTIVATE: u32 = 0x0006;
pub const WM_KILLFOCUS: u32 = 0x0008;
pub const WM_ENABLE: u32 = 0x000A;
pub const WM_SETTEXT: u32 = 0x000C;
pub const WM_CHAR: u32 = 0x0102;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_KEYUP: u32 = 0x0101;
pub const WM_SYSKEYDOWN: u32 = 0x0104;
pub const WM_SYSKEYUP: u32 = 0x0105;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_CTLCOLORSTATIC: u32 = 0x0138;
pub const WM_HOTKEY: u32 = 0x0312;

pub const WA_INACTIVE: usize = 0;

pub const EM_SETSEL: u32 = 0x00B1;
pub const EM_LINESCROLL: u32 = 0x00B6;
pub const EM_SCROLLCARET: u32 = 0x00B7;
pub const EM_REPLACESEL: u32 = 0x00C2;

pub const SW_HIDE: i32 = 0;
pub const SW_SHOWNORMAL: i32 = 1;
pub const SW_SHOWDEFAULT: i32 = 10;

pub const VK_TAB: u32 = 0x09;
pub const VK_ESCAPE: u32 = 0x1B;
pub const VK_UP: u32 = 0x26;
pub const VK_DOWN: u32 = 0x28;

/// `RGB(r,g,b)` (windef.h): `r | g<<8 | b<<16`.
pub const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | (g << 8) | (b << 16)
}

fn loword(v: usize) -> usize {
    v & 0xFFFF
}

/// Обрезать строку до `max_bytes` байт по границе символа (аналог `Q_strncpy(..., MAX_STRING)`).
pub fn truncate_to(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

// --- Минимальные типы (DEDUP при центральной склейке) -------------------------

/// DEDUP(win32): `HWND` — непрозрачный указатель окна; 0 = NULL.
#[allow(non_camel_case_types)]
pub type HWND = usize;
/// DEDUP(win32): `HBRUSH`.
#[allow(non_camel_case_types)]
pub type HBRUSH = usize;
/// DEDUP(win32): `HFONT`.
#[allow(non_camel_case_types)]
pub type HFONT = usize;
/// DEDUP(win32): адрес исходной `WNDPROC` строки ввода (`SysInputLineWndProc`).
pub type WndProcHandle = usize;
/// DEDUP(win32): `HINSTANCE` (`host.hInst`).
#[allow(non_camel_case_types)]
pub type HINSTANCE = usize;

/// DEDUP(engine): `host.type` — тип хоста (`HOST_NORMAL` / `HOST_DEDICATED`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HostType {
    #[default]
    Normal,
    Dedicated,
}

impl HostType {
    pub fn is_dedicated(self) -> bool {
        matches!(self, HostType::Dedicated)
    }
}

/// Раскладка окна из `Wcon_CreateConsole` ДО `AdjustWindowRect` (чистая часть).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleLayout {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub font_name: String,
    pub font_size: i32,
    /// Заголовок, обрезанный до `char title[63]` + NUL.
    pub title: String,
}

impl ConsoleLayout {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Чистая раскладка по веткам `Wcon_CreateConsole`:
/// normal → 536x364, Fixedsys 8, `Xash3D FWGS {version}`;
/// dedicated → 640x392, System 14, `Xash3D FWGS Dedicated Server`.
pub fn console_layout(host_type: HostType, version: &str) -> ConsoleLayout {
    let (right, bottom, font_name, font_size, title) = match host_type {
        HostType::Normal => (536, 364, "Fixedsys", 8, format!("Xash3D FWGS {version}")),
        HostType::Dedicated => (
            640,
            392,
            "System",
            14,
            "Xash3D FWGS Dedicated Server".to_string(),
        ),
    };
    ConsoleLayout {
        left: 0,
        top: 0,
        right,
        bottom,
        font_name: font_name.to_string(),
        font_size,
        title: truncate_to(&title, TITLE_LEN - 1),
    }
}

/// Хэндлы, которые бэкенд возвращает после создания окон (C-порядок создания
/// в `Wcon_CreateConsole` остаётся внутри реализации трейта).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CreatedWindows {
    pub main: HWND,
    pub buffer: HWND,
    pub input_line: HWND,
    pub button_submit: HWND,
    pub edit_background: HBRUSH,
    pub buffer_font: HFONT,
    pub sys_input_line_proc: WndProcHandle,
    /// Размеры ПОСЛЕ `AdjustWindowRect` (`windowWidth/windowHeight` в C).
    pub window_width: i32,
    pub window_height: i32,
}

// --- Трейт Win32-бэкенда: нейтральные дефолты (REALIZATION) --------------------

/// Локальный trait-движок для Win32 console API.
/// Дефолты — нейтральные реальные тела без паник: void-методы — no-op,
/// возвращающие — `0` / пустая строка / `None`, `auto_complete` — тождество,
/// `msg` — печать в stdout. Реальная реализация под Linux — [`PosixConBackend`]
/// (termios/POSIX FFI ниже); под Windows сигнатуры WinAPI оставлены как
/// документированные `extern`-объявления в `win32_ffi` (`#[cfg(windows)]`).
pub trait WinConBackend {
    /// `SetFocus(hwnd)`.
    fn set_focus(&mut self, _hwnd: HWND) {}
    /// `SetForegroundWindow(hwnd)`.
    fn set_foreground_window(&mut self, _hwnd: HWND) {}
    /// `SendMessage(hwnd, msg, wparam, lparam)` без строкового payload.
    fn send_message(&mut self, _hwnd: HWND, _msg: u32, _wparam: usize, _lparam: isize) -> isize {
        0
    }
    /// `SetWindowText(hwnd, text)`.
    fn set_window_text(&mut self, _hwnd: HWND, _text: &str) {}
    /// `GetWindowText(hwnd, buf, buf_len)` — возвращает содержимое (без NUL).
    fn get_window_text(&mut self, _hwnd: HWND, _buf_len: usize) -> String {
        String::new()
    }
    /// `SendMessage(hwnd, WM_ENABLE, enabled, 0)`.
    fn enable(&mut self, _hwnd: HWND, _enabled: bool) {}
    /// `SendMessage(hwnd, EM_SETSEL, start, end)`.
    fn set_selection(&mut self, _hwnd: HWND, _start: isize, _end: isize) {}
    /// `SendMessage(hwnd, EM_REPLACESEL, 0, text)`.
    fn replace_selection(&mut self, _hwnd: HWND, _text: &str) {}
    /// `SendMessage(hwnd, EM_LINESCROLL, 0, lines)`; в C передаётся `0xffff`.
    fn line_scroll(&mut self, _hwnd: HWND, _lines: isize) {}
    /// `SendMessage(hwnd, EM_SCROLLCARET, 0, 0)`.
    fn scroll_caret(&mut self, _hwnd: HWND) {}
    /// `UpdateWindow(hwnd)`.
    fn update_window(&mut self, _hwnd: HWND) {}
    /// `ShowWindow(hwnd, cmd)`.
    fn show_window(&mut self, _hwnd: HWND, _cmd: i32) {}
    /// `DestroyWindow(hwnd)`.
    fn destroy_window(&mut self, _hwnd: HWND) {}
    /// `DeleteObject(handle)` (кисть/шрифт).
    fn delete_object(&mut self, _handle: usize) {}
    /// `PostQuitMessage(code)`.
    fn post_quit_message(&mut self, _code: i32) {}
    /// `Sys_Quit()` движка.
    fn sys_quit(&mut self) {}
    /// `CreateSolidBrush(RGB(...))`.
    fn create_solid_brush(&mut self, _color: u32) -> HBRUSH {
        0
    }
    /// `SetBkColor(dc, color)`.
    fn set_bk_color(&mut self, _dc: usize, _color: u32) {}
    /// `SetTextColor(dc, color)`.
    fn set_text_color(&mut self, _dc: usize, _color: u32) {}
    /// `DefWindowProc(hwnd, msg, wparam, lparam)`.
    fn def_window_proc(&mut self, _hwnd: HWND, _msg: u32, _wparam: usize, _lparam: isize) -> isize {
        0
    }
    /// `CallWindowProc(orig_proc, hwnd, msg, wparam, lparam)`.
    fn call_window_proc(
        &mut self,
        _proc: WndProcHandle,
        _hwnd: HWND,
        _msg: u32,
        _wparam: usize,
        _lparam: isize,
    ) -> isize {
        0
    }
    /// `RegisterHotKey(hwnd, QUIT_ON_ESCAPE_ID, 0, VK_ESCAPE)`.
    fn register_hot_key(&mut self, _hwnd: HWND, _id: usize, _modifiers: u32, _vk: u32) {}
    /// `UnregisterClass(SYSCONSOLE, instance)`.
    fn unregister_class(&mut self, _class_name: &str, _instance: HINSTANCE) {}
    /// `Msg(...)` движка.
    fn msg(&mut self, text: &str) {
        use std::io::Write as _;
        let _ = std::io::stdout().write_all(text.as_bytes());
    }
    /// `Cmd_AutoComplete(buf)` — модифицирует буфер на месте; здесь возвращается новое значение.
    fn auto_complete(&mut self, input: &str) -> String {
        input.to_string()
    }
    /// Вся последовательность создания окон из `Wcon_CreateConsole`
    /// (RegisterClass/CreateWindowEx/CreateFont/AdjustWindowRect/...).
    /// `None` = создание не удалось (ошибка уже залогирована внутри реализации,
    /// C: `MsgDev(D_ERROR, "Can't register window class ...")` / `Can't create window`).
    fn create_console_windows(
        &mut self,
        _layout: &ConsoleLayout,
        _show_always: bool,
    ) -> Option<CreatedWindows> {
        None
    }
}

/// Нейтральный бэкенд на дефолтах трейта: любой вызов — реальное тело без паники.
#[derive(Debug, Default, Clone)]
pub struct StubBackend;
impl WinConBackend for StubBackend {}

// --- POSIX/Linux бэкенд: termios raw-mode + read/write/isatty (REALIZATION) ----

/// `ENOTTY` (25): fd не терминал — `tcgetattr`/`enable_raw_mode` честно ошибётся.
pub const ENOTTY: i32 = 25;
/// `EINTR` (4): прерывание сигналом — `read`/`write` повторяются.
pub const EINTR: i32 = 4;
/// `EIO` (5): `write` вернул 0 байт при ненулевом запросе.
pub const EIO: i32 = 5;
/// `ENOSYS` (38): значение `errno` для unsupported-операций в [`ConBackendError::errno`].
pub const ENOSYS: i32 = 38;

/// Ошибка POSIX-бэкенда. Trait-методы не имеют `Result` в сигнатуре (API PASS 1
/// сохранён), поэтому бэкенд записывает ошибку сюда (`last_error`) и возвращает
/// нейтральное значение; inherent-методы (`enable_raw_mode`, `read_line_input`,
/// `write_output`, ...) отдают эту ошибку вызывающему напрямую.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConBackendError {
    /// Системный вызов упал: `errno` (Linux).
    Io(i32),
    /// Операция не имеет эквивалента на терминале (Win32-окна/GDI).
    Unsupported(&'static str),
}

impl ConBackendError {
    /// `errno`, соответствующий ошибке (`ENOSYS`, если unsupported).
    pub fn errno(&self) -> i32 {
        match self {
            ConBackendError::Io(e) => *e,
            ConBackendError::Unsupported(_) => ENOSYS,
        }
    }
}

impl std::fmt::Display for ConBackendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConBackendError::Io(e) => write!(f, "POSIX I/O error (errno {e})"),
            ConBackendError::Unsupported(what) => {
                write!(f, "unsupported on POSIX terminal: {what}")
            }
        }
    }
}

impl std::error::Error for ConBackendError {}

/// dedup: локальный стенд-ин для libc `struct termios` (Linux layout, как в W2-B058).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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

// Linux flag bits / cc-индексы (termios.h), как cfmakeraw в glibc.
const BRKINT: u32 = 0x0002;
const ICRNL: u32 = 0x0100;
const INPCK: u32 = 0x0010;
const ISTRIP: u32 = 0x0020;
const IXON: u32 = 0x0400;
const OPOST: u32 = 0x0001;
const CS8: u32 = 0x0030;
const ECHO: u32 = 0x0008;
const ICANON: u32 = 0x0002;
const IEXTEN: u32 = 0x8000;
const ISIG: u32 = 0x0001;
const VTIME_CC: usize = 5;
const VMIN_CC: usize = 6;

/// `TCSANOW` (0) — применить настройки немедленно.
#[cfg(unix)]
const TCSANOW: std::ffi::c_int = 0;

/// Чистый `cfmakeraw`: raw-режим из сохранённого termios (без echo/canonical/
/// сигналов), `VMIN=1, VTIME=0`. Нюанс: с очищенным `OPOST` выводящему коду
/// нужен `\r\n`, а не голый `\n` (документированное ограничение терминала).
pub fn make_raw_termios(orig: &TermiosState) -> TermiosState {
    let mut t = *orig;
    t.c_iflag &= !(BRKINT | ICRNL | INPCK | ISTRIP | IXON);
    t.c_oflag &= !OPOST;
    t.c_cflag |= CS8;
    t.c_lflag &= !(ECHO | ICANON | IEXTEN | ISIG);
    t.c_cc[VMIN_CC] = 1;
    t.c_cc[VTIME_CC] = 0;
    t
}

// Настоящие libc-вызовы (Linux desktop target): сигнатуры совпадают с termios.h/unistd.h.
#[cfg(unix)]
extern "C" {
    fn tcgetattr(fd: std::ffi::c_int, termios: *mut TermiosState) -> std::ffi::c_int;
    fn tcsetattr(
        fd: std::ffi::c_int,
        action: std::ffi::c_int,
        termios: *const TermiosState,
    ) -> std::ffi::c_int;
    fn read(fd: std::ffi::c_int, buf: *mut u8, count: usize) -> isize;
    fn write(fd: std::ffi::c_int, buf: *const u8, count: usize) -> isize;
    fn isatty(fd: std::ffi::c_int) -> std::ffi::c_int;
}

// glibc/musl: адрес thread-local `errno`.
#[cfg(all(unix, target_env = "gnu"))]
extern "C" {
    fn __errno_location() -> *mut std::ffi::c_int;
}

#[cfg(all(unix, target_env = "gnu"))]
fn posix_errno() -> i32 {
    // SAFETY: glibc гарантирует валидный указатель на TLS errno.
    unsafe { *__errno_location() }
}

#[cfg(not(all(unix, target_env = "gnu")))]
fn posix_errno() -> i32 {
    0
}

/// Конкретный Linux/POSIX бэкенд консоли: stdin/stdout как строки ввода/вывода,
/// termios raw-mode для ввода посимвольно, `write(2)` — немедленный вывод без буфера.
/// `HWND`-идентификаторы контролов не используются: терминал один, вся оконная
/// семантика Win32 сведена к полям состояния (см. per-method таблицу в SUMMARY.md).
#[derive(Debug, Clone)]
pub struct PosixConBackend {
    /// Дескриптор ввода (по умолчанию 0 = stdin).
    pub input_fd: i32,
    /// Дескриптор вывода (по умолчанию 1 = stdout).
    pub output_fd: i32,
    /// Текущая строка ввода (аналог текста edit-контрола).
    pub input_line: String,
    /// Позиция курсора = последний `wparam` у `EM_SETSEL`.
    pub cursor: usize,
    /// `enable(..., false)` от dedicated-консоли (`Wcon_DisableInput`).
    pub input_enabled: bool,
    /// `(start, end)` последнего `EM_SETSEL`/`set_selection`; терминал выделения не рисует.
    pub selection: (isize, isize),
    /// `show_window`: `cmd != SW_HIDE` (видимость окна на терминале не переключается).
    pub visible: bool,
    /// Запрошен выход (`sys_quit`/`post_quit_message`); движок-склейка превращает в quit.
    pub quit_requested: bool,
    /// Код из `PostQuitMessage(code)`.
    pub quit_code: i32,
    /// Кандидаты для `Cmd_AutoComplete` (в C — команды движка; здесь задаёт интегратор).
    pub completions: Vec<String>,
    /// Цвет текста из `SetTextColor` (состояние; ANSI-последовательности не эмитируются).
    pub text_color: u32,
    /// Цвет фона из `SetBkColor` (состояние).
    pub bk_color: u32,
    /// Запрошенный цвет последнего `CreateSolidBrush` (кисть на терминале не создаётся).
    pub last_brush_color: u32,
    /// `(id, modifiers, vk)` последнего `RegisterHotKey`.
    pub hotkey: Option<(usize, u32, u32)>,
    /// `lines` последнего `line_scroll` (терминал скроллится сам при выводе).
    pub last_scroll_lines: isize,
    /// Количество `scroll_caret` (каретка терминала всегда после вывода).
    pub caret_scrolls: u64,
    /// Последняя ошибка (см. [`ConBackendError`]); `None` после успешной I/O-операции.
    pub last_error: Option<ConBackendError>,
    /// Включён ли raw-режим сейчас.
    pub raw_mode: bool,
    saved_termios: Option<TermiosState>,
}

/// Алиас под целевой Linux-таргет.
pub type LinuxConBackend = PosixConBackend;

impl Default for PosixConBackend {
    fn default() -> Self {
        Self {
            input_fd: 0,
            output_fd: 1,
            input_line: String::new(),
            cursor: 0,
            input_enabled: true,
            selection: (0, 0),
            visible: false,
            quit_requested: false,
            quit_code: 0,
            completions: Vec::new(),
            text_color: 0,
            bk_color: 0,
            last_brush_color: 0,
            hotkey: None,
            last_scroll_lines: 0,
            caret_scrolls: 0,
            last_error: None,
            raw_mode: false,
            saved_termios: None,
        }
    }
}

impl PosixConBackend {
    /// Бэкенд на stdin/stdout.
    pub fn new() -> Self {
        Self::default()
    }

    /// Бэкенд на произвольных дескрипторах (тесты/pipe/файлы).
    pub fn with_fds(input_fd: i32, output_fd: i32) -> Self {
        let mut s = Self::default();
        s.input_fd = input_fd;
        s.output_fd = output_fd;
        s
    }

    /// Бэкенд с заданным списком автодополнения.
    pub fn with_completions(mut self, completions: Vec<String>) -> Self {
        self.completions = completions;
        self
    }

    fn record(&mut self, e: ConBackendError) -> ConBackendError {
        self.last_error = Some(e.clone());
        e
    }

    fn unsupported(&mut self, what: &'static str) -> ConBackendError {
        self.record(ConBackendError::Unsupported(what))
    }

    /// `isatty(input_fd) == 1` через настоящий libc `isatty`.
    pub fn is_tty_input(&self) -> bool {
        #[cfg(unix)]
        {
            // SAFETY: fd — валидный дескриптор владельца; isatty только опрашивает.
            unsafe { isatty(self.input_fd) == 1 }
        }
        #[cfg(not(unix))]
        {
            false
        }
    }

    /// `isatty(output_fd) == 1` через настоящий libc `isatty`.
    pub fn is_tty_output(&self) -> bool {
        #[cfg(unix)]
        {
            // SAFETY: см. is_tty_input.
            unsafe { isatty(self.output_fd) == 1 }
        }
        #[cfg(not(unix))]
        {
            false
        }
    }

    /// Сохранить текущие настройки терминала и включить raw-mode
    /// (`tcgetattr` -> [`make_raw_termios`] -> `tcsetattr(TCSANOW)`).
    /// На не-tty дескрипторе — честный `Err(Io(ENOTTY))`, без паники.
    pub fn enable_raw_mode(&mut self) -> Result<(), ConBackendError> {
        #[cfg(unix)]
        {
            if self.raw_mode {
                return Ok(());
            }
            if !self.is_tty_input() {
                return Err(self.record(ConBackendError::Io(ENOTTY)));
            }
            let mut orig = TermiosState::default();
            // SAFETY: orig валиден на время вызова; tcgetattr пишет sizeof(TermiosState) байт.
            let rc = unsafe { tcgetattr(self.input_fd, &mut orig) };
            if rc != 0 {
                return Err(self.record(ConBackendError::Io(posix_errno())));
            }
            let raw = make_raw_termios(&orig);
            // SAFETY: raw — валидный TermiosState; TCSANOW применяет немедленно.
            let rc = unsafe { tcsetattr(self.input_fd, TCSANOW, &raw) };
            if rc != 0 {
                return Err(self.record(ConBackendError::Io(posix_errno())));
            }
            self.saved_termios = Some(orig);
            self.raw_mode = true;
            self.last_error = None;
            Ok(())
        }
        #[cfg(not(unix))]
        {
            Err(self.unsupported("termios raw mode (POSIX only)"))
        }
    }

    /// Вернуть сохранённые настройки (`tcsetattr(TCSANOW, saved)`); без raw — no-op `Ok`.
    pub fn restore_mode(&mut self) -> Result<(), ConBackendError> {
        #[cfg(unix)]
        {
            let Some(saved) = self.saved_termios else {
                self.raw_mode = false;
                return Ok(());
            };
            // SAFETY: saved получен от tcgetattr ранее и не менялся.
            let rc = unsafe { tcsetattr(self.input_fd, TCSANOW, &saved) };
            if rc != 0 {
                self.saved_termios = Some(saved);
                return Err(self.record(ConBackendError::Io(posix_errno())));
            }
            self.saved_termios = None;
            self.raw_mode = false;
            Ok(())
        }
        #[cfg(not(unix))]
        {
            self.raw_mode = false;
            Ok(())
        }
    }

    /// Весь текст в `output_fd` через настоящий `write(2)` с обработкой
    /// частичных записей и `EINTR`. Возвращает число записанных байт.
    pub fn write_output(&mut self, text: &str) -> Result<usize, ConBackendError> {
        #[cfg(unix)]
        {
            let bytes = text.as_bytes();
            let mut written = 0usize;
            while written < bytes.len() {
                // SAFETY: срез жив на время вызова; count не выходит за его конец.
                let n = unsafe {
                    write(
                        self.output_fd,
                        bytes[written..].as_ptr(),
                        bytes.len() - written,
                    )
                };
                if n > 0 {
                    written += n as usize;
                } else if n == 0 {
                    return Err(self.record(ConBackendError::Io(EIO)));
                } else {
                    let e = posix_errno();
                    if e == EINTR {
                        continue;
                    }
                    return Err(self.record(ConBackendError::Io(e)));
                }
            }
            self.last_error = None;
            Ok(written)
        }
        #[cfg(not(unix))]
        {
            let _ = text;
            Err(self.unsupported("write(2) (POSIX only)"))
        }
    }

    /// Один байт из `input_fd` через настоящий `read(2)`; `Ok(None)` — EOF.
    pub fn read_byte(&mut self) -> Result<Option<u8>, ConBackendError> {
        #[cfg(unix)]
        {
            let mut buf = [0u8; 1];
            loop {
                // SAFETY: buf валиден на 1 байт; read пишет не больше count.
                let n = unsafe { read(self.input_fd, buf.as_mut_ptr(), 1) };
                if n == 1 {
                    self.last_error = None;
                    return Ok(Some(buf[0]));
                }
                if n == 0 {
                    return Ok(None);
                }
                let e = posix_errno();
                if e == EINTR {
                    continue;
                }
                return Err(self.record(ConBackendError::Io(e)));
            }
        }
        #[cfg(not(unix))]
        {
            Err(self.unsupported("read(2) (POSIX only)"))
        }
    }

    /// Читать из `input_fd` до `\n` или EOF (аналог построчного ввода терминала);
    /// `\r` выбрасывается. Результат кладётся в `input_line` (обрезка до буфера ввода).
    pub fn read_line_input(&mut self) -> Result<String, ConBackendError> {
        let mut bytes: Vec<u8> = Vec::new();
        loop {
            match self.read_byte()? {
                None => break,
                Some(b'\n') => break,
                Some(b'\r') => {}
                Some(b) => bytes.push(b),
            }
        }
        let line = String::from_utf8_lossy(&bytes).into_owned();
        self.input_line = truncate_to(&line, INPUT_BUFFER_LEN - 1);
        self.cursor = self.input_line.len();
        Ok(line)
    }

    /// Общий префикс кандидатов [`Self::completions`], длиннее введённого;
    /// иначе — сам ввод. Алгоритм `Cmd_AutoComplete` для единственного/
    /// расходящегося набора префиксов.
    pub fn complete_prefix(&self, input: &str) -> String {
        let cands: Vec<&str> = self
            .completions
            .iter()
            .map(String::as_str)
            .filter(|c| c.len() > input.len() && c.starts_with(input))
            .collect();
        if cands.is_empty() {
            return input.to_string();
        }
        let mut common = cands[0].to_string();
        for c in &cands[1..] {
            let mut end = common.len().min(c.len());
            while end > 0
                && (!common.is_char_boundary(end)
                    || !c.is_char_boundary(end)
                    || &common[..end] != &c[..end])
            {
                end -= 1;
            }
            while end > 0 && !common.is_char_boundary(end) {
                end -= 1;
            }
            common.truncate(end);
            if common.len() <= input.len() {
                break;
            }
        }
        if common.len() > input.len() {
            common
        } else {
            input.to_string()
        }
    }
}

impl Drop for PosixConBackend {
    fn drop(&mut self) {
        // RAII: вернуть терминалу сохранённый режим, даже если владелец забыл restore_mode.
        if self.raw_mode {
            if let Some(saved) = self.saved_termios {
                #[cfg(unix)]
                {
                    // SAFETY: saved от tcgetattr; ошибка тут некритична (process завершается).
                    unsafe {
                        let _ = tcsetattr(self.input_fd, TCSANOW, &saved);
                    }
                }
                #[cfg(not(unix))]
                {
                    let _ = saved;
                }
            }
        }
    }
}

impl WinConBackend for PosixConBackend {
    fn set_focus(&mut self, _hwnd: HWND) {
        self.unsupported("SetFocus: у терминала нет оконного фокуса");
    }
    fn set_foreground_window(&mut self, _hwnd: HWND) {
        self.unsupported("SetForegroundWindow: у терминала нет оконного фокуса");
    }
    fn send_message(&mut self, _hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize {
        match msg {
            // Единственный маппящийся на терминал месседж: EM_SETSEL = курсор в конец строки.
            EM_SETSEL => {
                self.cursor = wparam;
                self.selection = (wparam as isize, lparam);
                0
            }
            _ => {
                self.unsupported("SendMessage: оконные сообщения не применимы к терминалу");
                0
            }
        }
    }
    fn set_window_text(&mut self, _hwnd: HWND, text: &str) {
        self.input_line = truncate_to(text, INPUT_BUFFER_LEN - 1);
        self.cursor = self.input_line.len();
    }
    fn get_window_text(&mut self, _hwnd: HWND, buf_len: usize) -> String {
        if buf_len == 0 {
            String::new()
        } else {
            truncate_to(&self.input_line, buf_len - 1)
        }
    }
    fn enable(&mut self, _hwnd: HWND, enabled: bool) {
        self.input_enabled = enabled;
    }
    fn set_selection(&mut self, _hwnd: HWND, start: isize, end: isize) {
        self.selection = (start, end);
    }
    fn replace_selection(&mut self, _hwnd: HWND, text: &str) {
        // Вывод консоли (`Wcon_Print` -> EM_REPLACESEL): текст пишется в stdout.
        let _ = self.write_output(text);
    }
    fn line_scroll(&mut self, _hwnd: HWND, lines: isize) {
        // Терминал скроллится сам при выводе с \n; запрос только запоминаем.
        self.last_scroll_lines = lines;
    }
    fn scroll_caret(&mut self, _hwnd: HWND) {
        self.caret_scrolls += 1;
    }
    fn update_window(&mut self, _hwnd: HWND) {
        // write(2) не буферизован: перерисовывать нечего.
    }
    fn show_window(&mut self, _hwnd: HWND, cmd: i32) {
        self.visible = cmd != SW_HIDE;
    }
    fn destroy_window(&mut self, _hwnd: HWND) {
        if self.raw_mode {
            let _ = self.restore_mode();
        } else {
            self.unsupported("DestroyWindow: окон не создавалось");
        }
    }
    fn delete_object(&mut self, _handle: usize) {
        self.unsupported("DeleteObject: GDI-объектов на терминале нет");
    }
    fn post_quit_message(&mut self, code: i32) {
        self.quit_requested = true;
        self.quit_code = code;
    }
    fn sys_quit(&mut self) {
        self.quit_requested = true;
        self.quit_code = 0;
    }
    fn create_solid_brush(&mut self, color: u32) -> HBRUSH {
        self.last_brush_color = color;
        self.unsupported("CreateSolidBrush: GDI-кисти на терминале нет");
        0
    }
    fn set_bk_color(&mut self, _dc: usize, color: u32) {
        self.bk_color = color;
    }
    fn set_text_color(&mut self, _dc: usize, color: u32) {
        self.text_color = color;
    }
    fn def_window_proc(&mut self, _hwnd: HWND, _msg: u32, _wparam: usize, _lparam: isize) -> isize {
        self.unsupported("DefWindowProc: оконной процедуры нет");
        0
    }
    fn call_window_proc(
        &mut self,
        _proc: WndProcHandle,
        _hwnd: HWND,
        _msg: u32,
        _wparam: usize,
        _lparam: isize,
    ) -> isize {
        self.unsupported("CallWindowProc: исходная WNDPROC отсутствует");
        0
    }
    fn register_hot_key(&mut self, _hwnd: HWND, id: usize, modifiers: u32, vk: u32) {
        // Esc-quit на терминале ловится чтением байта 0x1b в raw-режиме (read_byte).
        self.hotkey = Some((id, modifiers, vk));
    }
    fn unregister_class(&mut self, _class_name: &str, _instance: HINSTANCE) {
        self.unsupported("UnregisterClass: оконный класс не регистрировался");
    }
    fn msg(&mut self, text: &str) {
        let _ = self.write_output(text);
    }
    fn auto_complete(&mut self, input: &str) -> String {
        self.complete_prefix(input)
    }
    fn create_console_windows(
        &mut self,
        _layout: &ConsoleLayout,
        _show_always: bool,
    ) -> Option<CreatedWindows> {
        self.unsupported("CreateWindowEx: на Linux консоль — терминал, окон не создаём");
        None
    }
}

// --- Win32 FFI: документированные сигнатуры (только #[cfg(windows)]) -----------
//
// На Windows-таргете настоящая реализация трейта зовёт эти функции; типы
// HWND/HBRUSH/HFONT/HINSTANCE здесь — usize-заглушки крейта (= указатели, 0=NULL,
// DEDUP при склейке). На Linux модуль не компилируется и не линкуется.
#[cfg(windows)]
mod win32_ffi {
    #![allow(dead_code)]
    #![allow(non_snake_case)]

    use super::*;

    extern "system" {
        /// `HWND SetFocus(HWND)` — winuser.h.
        pub fn SetFocus(hwnd: HWND) -> HWND;
        /// `BOOL SetForegroundWindow(HWND)` — winuser.h.
        pub fn SetForegroundWindow(hwnd: HWND) -> i32;
        /// `LRESULT SendMessageA(HWND, UINT, WPARAM, LPARAM)` — winuser.h.
        pub fn SendMessageA(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize;
        /// `BOOL SetWindowTextA(HWND, LPCSTR)` — winuser.h.
        pub fn SetWindowTextA(hwnd: HWND, text: *const u8) -> i32;
        /// `int GetWindowTextA(HWND, LPSTR, int)` — winuser.h.
        pub fn GetWindowTextA(hwnd: HWND, buf: *mut u8, buf_len: i32) -> i32;
        /// `BOOL EnableWindow(HWND, BOOL)` — winuser.h.
        pub fn EnableWindow(hwnd: HWND, enable: i32) -> i32;
        /// `BOOL UpdateWindow(HWND)` — winuser.h.
        pub fn UpdateWindow(hwnd: HWND) -> i32;
        /// `BOOL ShowWindow(HWND, int)` — winuser.h.
        pub fn ShowWindow(hwnd: HWND, cmd_show: i32) -> i32;
        /// `BOOL DestroyWindow(HWND)` — winuser.h.
        pub fn DestroyWindow(hwnd: HWND) -> i32;
        /// `HGDIOBJ DeleteObject(HGDIOBJ)` — wingdi.h (кисть/шрифт).
        pub fn DeleteObject(handle: usize) -> i32;
        /// `void PostQuitMessage(int)` — winuser.h.
        pub fn PostQuitMessage(code: i32);
        /// `HBRUSH CreateSolidBrush(COLORREF)` — wingdi.h.
        pub fn CreateSolidBrush(color: u32) -> HBRUSH;
        /// `COLORREF SetBkColor(HDC, COLORREF)` — wingdi.h.
        pub fn SetBkColor(dc: usize, color: u32) -> u32;
        /// `COLORREF SetTextColor(HDC, COLORREF)` — wingdi.h.
        pub fn SetTextColor(dc: usize, color: u32) -> u32;
        /// `LRESULT DefWindowProcA(HWND, UINT, WPARAM, LPARAM)` — winuser.h.
        pub fn DefWindowProcA(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize;
        /// `LRESULT CallWindowProcA(WNDPROC, HWND, UINT, WPARAM, LPARAM)` — winuser.h.
        pub fn CallWindowProcA(
            proc: WndProcHandle,
            hwnd: HWND,
            msg: u32,
            wparam: usize,
            lparam: isize,
        ) -> isize;
        /// `BOOL RegisterHotKey(HWND, int, UINT, UINT)` — winuser.h.
        pub fn RegisterHotKey(hwnd: HWND, id: i32, modifiers: u32, vk: u32) -> i32;
        /// `BOOL UnregisterClassA(LPCSTR, HINSTANCE)` — winuser.h.
        pub fn UnregisterClassA(class_name: *const u8, instance: HINSTANCE) -> i32;
        /// `ATOM RegisterClassA(const WNDCLASSA*)` — winuser.h (указатель на фиктивную WNDCLASSA-структуру).
        pub fn RegisterClassA(wnd_class: *const u8) -> u16;
        /// `BOOL AdjustWindowRect(LPRECT, DWORD, BOOL)` — winuser.h (RECT = 4 x i32).
        pub fn AdjustWindowRect(rect: *mut i32, style: u32, menu: i32) -> i32;
        /// `HWND CreateWindowExA(DWORD, LPCSTR, LPCSTR, DWORD, int, int, int, int, HWND, HMENU, HINSTANCE, LPVOID)` — winuser.h.
        #[allow(clippy::too_many_arguments)]
        pub fn CreateWindowExA(
            ex_style: u32,
            class_name: *const u8,
            window_name: *const u8,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: HWND,
            menu: usize,
            instance: HINSTANCE,
            param: usize,
        ) -> HWND;
        /// `HFONT CreateFontA(...)` — wingdi.h (шрифт буфера; параметры как в Wcon_CreateConsole).
        #[allow(clippy::too_many_arguments)]
        pub fn CreateFontA(
            height: i32,
            width: i32,
            escapement: i32,
            orientation: i32,
            weight: i32,
            italic: u32,
            underline: u32,
            strike_out: u32,
            char_set: u8,
            out_precision: u8,
            clip_precision: u8,
            quality: u8,
            pitch_and_family: u8,
            face_name: *const u8,
        ) -> HFONT;
        /// `LONG_PTR SetWindowLongA(HWND, int, LONG_PTR)` — winuser.h (подмена WNDPROC строки ввода).
        pub fn SetWindowLongA(hwnd: HWND, index: i32, new_long: isize) -> isize;
    }
}

/// Порт `WinConData` (`s_wcd`): состояние + бэкенд.
///
/// DEDUP: поля-хэндлы (`HWND/HBRUSH/HFONT`) и [`HostType`] — кандидаты
/// на общий тип с движковой склейкой; `console_text/returned_text/history_lines`
/// в C — `char[MAX_STRING]` (см. [`MAX_STRING`]), здесь `String` с обрезкой.
pub struct WinConData<B: WinConBackend> {
    pub backend: B,
    /// DEDUP(engine): `host.type`.
    pub host_type: HostType,
    /// DEDUP(engine): `host.state == HOST_ERR_FATAL`.
    pub host_fatal: bool,
    /// DEDUP(win32): `host.hInst`.
    pub instance: HINSTANCE,

    pub title: String,
    pub hwnd: HWND,
    pub hwnd_buffer: HWND,
    pub hwnd_button_submit: HWND,
    pub hbr_edit_background: HBRUSH,
    pub hf_buffer_font: HFONT,
    pub hwnd_input_line: HWND,
    pub sys_input_line_wnd_proc: WndProcHandle,

    pub console_text: String,
    pub returned_text: String,
    pub history_lines: [String; COMMAND_HISTORY],
    pub next_history_line: i32,
    pub history_line: i32,
    pub status: bool,
    pub window_width: i32,
    pub window_height: i32,
    pub out_len: usize,
}

/// Удобный алиас конси с нейтральным `StubBackend`.
pub type WinCon = WinConData<StubBackend>;

impl<B: WinConBackend> WinConData<B> {
    pub fn new(backend: B, host_type: HostType) -> Self {
        Self {
            backend,
            host_type,
            host_fatal: false,
            instance: 0,
            title: String::new(),
            hwnd: 0,
            hwnd_buffer: 0,
            hwnd_button_submit: 0,
            hbr_edit_background: 0,
            hf_buffer_font: 0,
            hwnd_input_line: 0,
            sys_input_line_wnd_proc: 0,
            console_text: String::new(),
            returned_text: String::new(),
            history_lines: std::array::from_fn(|_| String::new()),
            next_history_line: 0,
            history_line: 0,
            status: false,
            window_width: 0,
            window_height: 0,
            out_len: 0,
        }
    }

    pub fn with_instance(mut self, instance: HINSTANCE) -> Self {
        self.instance = instance;
        self
    }

    pub fn is_dedicated(&self) -> bool {
        self.host_type.is_dedicated()
    }

    // --- Чистая логика строки ввода -------------------------------------------

    fn history_index(line: i32) -> usize {
        // C: `historyLines[line % COMMAND_HISTORY]`; индексы неотрицательны
        // при соблюдении инвариантов, rem_euclid страхует от отрицательных.
        line.rem_euclid(COMMAND_HISTORY as i32) as usize
    }

    pub fn history_text(&self) -> &str {
        &self.history_lines[Self::history_index(self.history_line)]
    }

    /// VK_UP (C): если не упёрлись в начало окна истории — шаг назад;
    /// возвращает ВСЕГДА текущую строку (даже пустую при пустой истории).
    pub fn history_up(&mut self) -> String {
        if self.next_history_line - self.history_line < COMMAND_HISTORY as i32
            && self.history_line > 0
        {
            self.history_line -= 1;
        }
        self.history_text().to_string()
    }

    /// VK_DOWN (C): `None`, если уже на `nextHistoryLine` (свежая строка).
    pub fn history_down(&mut self) -> Option<String> {
        if self.history_line == self.next_history_line {
            return None;
        }
        self.history_line += 1;
        Some(self.history_text().to_string())
    }

    /// Submit строки свойства Enter в `Wcon_InputLineProc` (чистая часть):
    /// дописать в `consoleText` с запасом 5 (`sizeof - len - 5`), затем `"\n"`;
    /// скопировать в историю (`Q_strncpy(..., MAX_STRING)`), сдвинуть указатели.
    /// Возвращает обрезанную до `MAX_STRING-1` копию принятой строки истории.
    pub fn submit_line(&mut self, input_buffer: &str) -> String {
        let budget = MAX_STRING.saturating_sub(self.console_text.len() + 5);
        let accepted = truncate_to(input_buffer, budget);
        self.console_text.push_str(&accepted);
        self.console_text.push('\n');
        self.console_text = truncate_to(&self.console_text, MAX_STRING - 1);

        let stored = truncate_to(input_buffer, MAX_STRING - 1);
        let idx = Self::history_index(self.next_history_line);
        self.history_lines[idx] = stored.clone();
        self.next_history_line += 1;
        self.history_line = self.next_history_line;
        stored
    }

    /// `Wcon_Input`: если `consoleText` пустой — `None`;
    /// иначе копия в `returnedText`, очистка `consoleText`.
    pub fn input(&mut self) -> Option<String> {
        if self.console_text.is_empty() {
            return None;
        }
        self.returned_text = truncate_to(&self.console_text.clone(), MAX_STRING - 1);
        self.console_text.clear();
        Some(self.returned_text.clone())
    }

    // --- Публичные функции C ----------------------------------------------------

    /// `Wcon_DisableInput`: только dedicated.
    pub fn disable_input(&mut self) {
        if !self.is_dedicated() {
            return;
        }
        self.backend.enable(self.hwnd_button_submit, false);
        self.backend.enable(self.hwnd_input_line, false);
    }

    /// `Wcon_SetInputText`: `SetWindowText` + `EM_SETSEL(len, -1)`.
    pub fn set_input_text(&mut self, input_text: &str) {
        self.backend
            .set_window_text(self.hwnd_input_line, input_text);
        self.backend
            .send_message(self.hwnd_input_line, EM_SETSEL, input_text.len(), -1);
    }

    /// `Wcon_Clear`: только dedicated.
    pub fn clear(&mut self) {
        if !self.is_dedicated() {
            return;
        }
        self.backend.set_selection(self.hwnd_buffer, 0, -1);
        self.backend.replace_selection(self.hwnd_buffer, "");
        self.backend.update_window(self.hwnd_buffer);
    }

    /// `Wcon_KeyEvent(key, down)` — `true`, если клавиша обработана (return 1).
    pub fn key_event(&mut self, key: u32, down: bool) -> bool {
        if !down {
            return false;
        }
        match key {
            VK_TAB => {
                let buf = self
                    .backend
                    .get_window_text(self.hwnd_input_line, INPUT_BUFFER_LEN);
                let completed = self.backend.auto_complete(&buf);
                self.set_input_text(&completed);
                true
            }
            VK_DOWN => match self.history_down() {
                Some(text) => {
                    self.set_input_text(&text);
                    true
                }
                None => false,
            },
            VK_UP => {
                let text = self.history_up();
                self.set_input_text(&text);
                true
            }
            _ => false,
        }
    }

    /// `Wcon_WndProc` (статический в C).
    pub fn wnd_proc(&mut self, hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize {
        match msg {
            WM_ACTIVATE => {
                if loword(wparam) != WA_INACTIVE {
                    self.backend.set_focus(self.hwnd_input_line);
                }
            }
            WM_CLOSE => {
                if self.host_fatal {
                    self.backend.post_quit_message(0);
                } else {
                    self.backend.sys_quit();
                }
                return 0;
            }
            WM_CTLCOLORSTATIC => {
                if lparam as usize == self.hwnd_buffer {
                    let dc = wparam;
                    self.backend.set_bk_color(dc, rgb(0x90, 0x90, 0x90));
                    self.backend.set_text_color(dc, rgb(0xff, 0xff, 0xff));
                    return self.hbr_edit_background as isize;
                }
            }
            WM_COMMAND => {
                // C сравнивает весь wParam с SUBMIT_ID — сохраняю как есть.
                if wparam == SUBMIT_ID {
                    self.backend
                        .send_message(self.hwnd_input_line, WM_CHAR, 13, 0);
                    self.backend.set_focus(self.hwnd_input_line);
                }
            }
            WM_HOTKEY => {
                if loword(wparam) == QUIT_ON_ESCAPE_ID {
                    self.backend.post_quit_message(0);
                }
            }
            WM_CREATE => {
                self.hbr_edit_background = self.backend.create_solid_brush(rgb(0x90, 0x90, 0x90));
            }
            _ => {}
        }
        self.backend.def_window_proc(hwnd, msg, wparam, lparam)
    }

    /// `Wcon_InputLineProc` (экспортируется в C, но фактически внутренний).
    pub fn input_line_proc(&mut self, hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize {
        match msg {
            WM_KILLFOCUS => {
                if wparam == self.hwnd {
                    self.backend.set_focus(hwnd);
                    return 0;
                }
            }
            WM_SYSKEYDOWN | WM_KEYDOWN => {
                if self.key_event(loword(wparam) as u32, true) {
                    return 0;
                }
            }
            WM_SYSKEYUP | WM_KEYUP => {
                if self.key_event(loword(wparam) as u32, false) {
                    return 0;
                }
            }
            WM_CHAR => {
                if self.key_event(wparam as u32, true) {
                    return 0;
                }
                if wparam == 13 && !self.host_fatal {
                    let input_buffer = self
                        .backend
                        .get_window_text(self.hwnd_input_line, INPUT_BUFFER_LEN);
                    self.submit_line(&input_buffer);
                    self.backend.set_window_text(self.hwnd_input_line, "");
                    self.backend.msg(&format!(">{input_buffer}\n"));
                    return 0;
                }
            }
            _ => {}
        }
        self.backend
            .call_window_proc(self.sys_input_line_wnd_proc, hwnd, msg, wparam, lparam)
    }

    /// `Wcon_Print`: при переполнении (`outLen >= 0x7fff`) — выделить всё
    /// и заменить вместо дописывания; затем replacedsel + скролл вниз.
    pub fn print(&mut self, p_msg: &str) {
        let len = p_msg.len();
        self.out_len += len;
        if self.out_len >= OUT_LEN_LIMIT {
            self.backend.set_selection(self.hwnd_buffer, 0, -1);
            self.out_len = len;
        }
        self.backend.replace_selection(self.hwnd_buffer, p_msg);
        self.backend.line_scroll(self.hwnd_buffer, 0xffff);
        self.backend.scroll_caret(self.hwnd_buffer);
    }

    /// `Wcon_CreateConsole`: `-nowcon` → ранний выход; раскладка — чистая,
    /// создание окон — бэкенд. `status` повторяет `con_showalways`
    /// (показ/фокус при `true` делает бэкенд, как и в C-последовательности).
    pub fn create_console(&mut self, nowcon: bool, version: &str, con_showalways: bool) {
        if nowcon {
            return;
        }
        let layout = console_layout(self.host_type, version);
        self.title = layout.title.clone();
        let Some(created) = self.backend.create_console_windows(&layout, con_showalways) else {
            return;
        };
        self.hwnd = created.main;
        self.hwnd_buffer = created.buffer;
        self.hwnd_input_line = created.input_line;
        self.hwnd_button_submit = created.button_submit;
        self.hbr_edit_background = created.edit_background;
        self.hf_buffer_font = created.buffer_font;
        self.sys_input_line_wnd_proc = created.sys_input_line_proc;
        self.window_width = created.window_width;
        self.window_height = created.window_height;
        self.status = con_showalways;
    }

    /// `Wcon_Init` — пустая в оригинале (команды регистрировались только
    /// dedicated, но тела нет). Сохраняю no-op.
    pub fn init(&mut self) {}

    /// `Wcon_DestroyConsole`: `UnregisterClass` вызывается безусловно (вне if).
    pub fn destroy_console(&mut self) {
        if self.hwnd != 0 {
            self.backend.delete_object(self.hbr_edit_background);
            self.backend.delete_object(self.hf_buffer_font);

            if self.is_dedicated() {
                self.backend.show_window(self.hwnd_button_submit, SW_HIDE);
                self.backend.destroy_window(self.hwnd_button_submit);
                self.hwnd_button_submit = 0;

                self.backend.show_window(self.hwnd_input_line, SW_HIDE);
                self.backend.destroy_window(self.hwnd_input_line);
                self.hwnd_input_line = 0;
            }

            self.backend.show_window(self.hwnd_buffer, SW_HIDE);
            self.backend.destroy_window(self.hwnd_buffer);
            self.hwnd_buffer = 0;

            self.backend.show_window(self.hwnd, SW_HIDE);
            self.backend.destroy_window(self.hwnd);
            self.hwnd = 0;
        }
        self.backend.unregister_class(SYSCONSOLE, self.instance);
    }

    /// `Wcon_ShowConsole(show)`: no-op без окна или при том же статусе.
    pub fn show_console(&mut self, show: bool) {
        if self.hwnd == 0 || show == self.status {
            return;
        }
        self.status = show;
        if show {
            self.backend.show_window(self.hwnd, SW_SHOWNORMAL);
            self.backend.line_scroll(self.hwnd_buffer, 0xffff);
        } else {
            self.backend.show_window(self.hwnd, SW_HIDE);
        }
    }

    /// `Wcon_RegisterHotkeys`: фокус на окно + Esc = quit.
    pub fn register_hotkeys(&mut self) {
        self.backend.set_focus(self.hwnd);
        self.backend
            .register_hot_key(self.hwnd, QUIT_ON_ESCAPE_ID, 0, VK_ESCAPE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default, Clone)]
    struct Fake {
        events: Vec<String>,
        window_text: String,
        completed: String,
        created: Option<CreatedWindows>,
    }

    impl Fake {
        fn has(&self, needle: &str) -> bool {
            self.events.iter().any(|e| e.contains(needle))
        }
    }

    impl WinConBackend for Fake {
        fn set_focus(&mut self, hwnd: HWND) {
            self.events.push(format!("set_focus:{hwnd}"));
        }
        fn send_message(&mut self, hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
            self.events.push(format!("send:{hwnd}:{msg:#x}:{w}:{l}"));
            0
        }
        fn set_window_text(&mut self, hwnd: HWND, text: &str) {
            self.events.push(format!("set_text:{hwnd}:{text}"));
            self.window_text = text.to_string();
        }
        fn get_window_text(&mut self, _hwnd: HWND, _len: usize) -> String {
            self.window_text.clone()
        }
        fn enable(&mut self, hwnd: HWND, enabled: bool) {
            self.events.push(format!("enable:{hwnd}:{enabled}"));
        }
        fn set_selection(&mut self, hwnd: HWND, start: isize, end: isize) {
            self.events.push(format!("sel:{hwnd}:{start}:{end}"));
        }
        fn replace_selection(&mut self, hwnd: HWND, text: &str) {
            self.events.push(format!("replace:{hwnd}:{text}"));
        }
        fn line_scroll(&mut self, hwnd: HWND, lines: isize) {
            self.events.push(format!("linescroll:{hwnd}:{lines}"));
        }
        fn scroll_caret(&mut self, hwnd: HWND) {
            self.events.push(format!("caret:{hwnd}"));
        }
        fn update_window(&mut self, hwnd: HWND) {
            self.events.push(format!("update:{hwnd}"));
        }
        fn show_window(&mut self, hwnd: HWND, cmd: i32) {
            self.events.push(format!("show:{hwnd}:{cmd}"));
        }
        fn destroy_window(&mut self, hwnd: HWND) {
            self.events.push(format!("destroy:{hwnd}"));
        }
        fn delete_object(&mut self, handle: usize) {
            self.events.push(format!("delete_obj:{handle}"));
        }
        fn post_quit_message(&mut self, code: i32) {
            self.events.push(format!("post_quit:{code}"));
        }
        fn sys_quit(&mut self) {
            self.events.push("sys_quit".into());
        }
        fn create_solid_brush(&mut self, color: u32) -> HBRUSH {
            self.events.push(format!("brush:{color:#x}"));
            77
        }
        fn set_bk_color(&mut self, dc: usize, color: u32) {
            self.events.push(format!("bk:{dc}:{color:#x}"));
        }
        fn set_text_color(&mut self, dc: usize, color: u32) {
            self.events.push(format!("fg:{dc}:{color:#x}"));
        }
        fn def_window_proc(&mut self, _h: HWND, _m: u32, _w: usize, _l: isize) -> isize {
            self.events.push("defproc".into());
            42
        }
        fn call_window_proc(&mut self, p: usize, _h: HWND, _m: u32, _w: usize, _l: isize) -> isize {
            self.events.push(format!("callproc:{p}"));
            43
        }
        fn register_hot_key(&mut self, hwnd: HWND, id: usize, _mod: u32, vk: u32) {
            self.events.push(format!("hotkey:{hwnd}:{id}:{vk}"));
        }
        fn unregister_class(&mut self, name: &str, inst: HINSTANCE) {
            self.events.push(format!("unreg:{name}:{inst}"));
        }
        fn msg(&mut self, text: &str) {
            self.events.push(format!("msg:{text}"));
        }
        fn auto_complete(&mut self, input: &str) -> String {
            self.events.push(format!("complete:{input}"));
            if self.completed.is_empty() {
                input.to_string()
            } else {
                self.completed.clone()
            }
        }
        fn create_console_windows(
            &mut self,
            layout: &ConsoleLayout,
            show: bool,
        ) -> Option<CreatedWindows> {
            self.events.push(format!(
                "create:{}:{}:{}",
                layout.title, layout.font_name, show
            ));
            self.created
        }
    }

    fn con(host: HostType) -> WinConData<Fake> {
        WinConData::new(Fake::default(), host)
    }

    #[test]
    fn input_empty_then_submit() {
        let mut c = con(HostType::Dedicated);
        assert_eq!(c.input(), None);
        c.submit_line("say hello");
        assert_eq!(c.console_text, "say hello\n");
        assert_eq!(c.input().as_deref(), Some("say hello\n"));
        assert_eq!(c.returned_text, "say hello\n");
        assert!(c.console_text.is_empty());
        assert_eq!(c.input(), None);
    }

    #[test]
    fn submit_appends_and_history_pointers() {
        let mut c = con(HostType::Dedicated);
        c.submit_line("one");
        c.submit_line("two");
        assert_eq!(c.console_text, "one\ntwo\n");
        assert_eq!(c.history_lines[0], "one");
        assert_eq!(c.history_lines[1], "two");
        assert_eq!(c.next_history_line, 2);
        assert_eq!(c.history_line, 2);
    }

    #[test]
    fn submit_truncates_long_line() {
        let mut c = con(HostType::Dedicated);
        let long = "a".repeat(300);
        c.submit_line(&long);
        // бюджет: 256 - 0 - 5 = 251 символ + '\n'
        assert_eq!(c.console_text.len(), 252);
        assert!(c.console_text.ends_with('\n'));
        assert_eq!(c.history_lines[0].len(), MAX_STRING - 1);
    }

    #[test]
    fn history_navigation_via_vk_up_down() {
        let mut c = con(HostType::Dedicated);
        c.submit_line("one");
        c.submit_line("two");

        assert!(c.key_event(VK_UP, true));
        assert_eq!(c.backend.window_text, "two");
        assert!(c.key_event(VK_UP, true));
        assert_eq!(c.backend.window_text, "one");
        assert!(c.key_event(VK_DOWN, true));
        assert_eq!(c.backend.window_text, "two");
        // C-кворк: DOWN с последней сохранённой строки ведёт в пустой слот.
        assert!(c.key_event(VK_DOWN, true));
        assert_eq!(c.backend.window_text, "");
        // Дальше — конец истории: не обработана.
        assert!(!c.key_event(VK_DOWN, true));
        // Key-up никогда не перехватывается.
        assert!(!c.key_event(VK_UP, false));
        assert!(!c.key_event(VK_TAB, false));
    }

    #[test]
    fn history_up_empty_quirk() {
        let mut c = con(HostType::Dedicated);
        // Пустая история: UP всё равно «обработан» и ставит пустой текст.
        assert!(c.key_event(VK_UP, true));
        assert_eq!(c.backend.window_text, "");
        assert!(!c.key_event(VK_DOWN, true));
    }

    #[test]
    fn history_wraps_at_64() {
        let mut c = con(HostType::Dedicated);
        c.next_history_line = 63;
        c.history_line = 63;
        c.submit_line("x");
        assert_eq!(c.history_lines[63], "x");
        assert_eq!(c.next_history_line, 64);
        assert_eq!(c.history_line, 64);
        assert_eq!(c.history_up(), "x");
        assert_eq!(c.history_line, 63);
        // DOWN: 63 -> 64, индекс 64 % 64 = 0 (пустой слот).
        assert_eq!(c.history_down(), Some(String::new()));
    }

    #[test]
    fn vk_tab_autocompletes() {
        let mut c = con(HostType::Dedicated);
        c.backend.window_text = "sv_".into();
        c.backend.completed = "sv_cheats".into();
        assert!(c.key_event(VK_TAB, true));
        assert_eq!(c.backend.window_text, "sv_cheats");
        assert!(c.backend.has("complete:sv_"));
    }

    #[test]
    fn print_overflow_resets_out_len() {
        let mut c = con(HostType::Normal);
        c.hwnd_buffer = 5;
        c.out_len = OUT_LEN_LIMIT - 1;
        c.print("ab");
        assert_eq!(c.out_len, 2);
        assert!(c.backend.has("sel:5:0:-1"));
        assert!(c.backend.has("replace:5:ab"));
        assert!(c.backend.has("linescroll:5:65535"));
        assert!(c.backend.has("caret:5"));

        // Без переполнения выделения нет.
        let mut c2 = con(HostType::Normal);
        c2.hwnd_buffer = 5;
        c2.print("hi");
        assert_eq!(c2.out_len, 2);
        assert!(!c2.backend.has("sel:"));
    }

    #[test]
    fn layouts_match_c_branches() {
        let n = console_layout(HostType::Normal, "1.2.3");
        assert_eq!(
            (n.right, n.bottom, n.font_name.as_str(), n.font_size),
            (536, 364, "Fixedsys", 8)
        );
        assert_eq!(n.title, "Xash3D FWGS 1.2.3");
        assert_eq!((n.width(), n.height()), (536, 364));

        let d = console_layout(HostType::Dedicated, "9.9");
        assert_eq!(
            (d.right, d.bottom, d.font_name.as_str(), d.font_size),
            (640, 392, "System", 14)
        );
        assert_eq!(d.title, "Xash3D FWGS Dedicated Server");

        // TITLE_LEN обрезка.
        let long = console_layout(HostType::Normal, &"v".repeat(100));
        assert_eq!(long.title.len(), TITLE_LEN - 1);
    }

    #[test]
    fn wnd_proc_close_and_command_and_create() {
        let mut c = con(HostType::Dedicated);
        c.hwnd_input_line = 9;
        // WM_CLOSE без фатальной ошибки → Sys_Quit, возврат 0.
        assert_eq!(c.wnd_proc(1, WM_CLOSE, 0, 0), 0);
        assert!(c.backend.has("sys_quit"));
        // Фатальная → PostQuitMessage.
        c.host_fatal = true;
        assert_eq!(c.wnd_proc(1, WM_CLOSE, 0, 0), 0);
        assert!(c.backend.has("post_quit:0"));
        // WM_COMMAND/SUBMIT_ID → WM_CHAR 13 в строку ввода + фокус, затем DefWindowProc.
        c.backend.events.clear();
        assert_eq!(c.wnd_proc(1, WM_COMMAND, SUBMIT_ID, 0), 42);
        assert!(c.backend.has(&format!("send:9:{WM_CHAR:#x}:13:0")));
        assert!(c.backend.has("set_focus:9"));
        assert!(c.backend.has("defproc"));
        // WM_CREATE → кисть 0x909090.
        c.hbr_edit_background = 0;
        c.wnd_proc(1, WM_CREATE, 0, 0);
        assert_eq!(c.hbr_edit_background, 77);
        assert!(c
            .backend
            .has(&format!("brush:{:#x}", rgb(0x90, 0x90, 0x90))));
        // WM_HOTKEY/QUIT_ON_ESCAPE_ID → PostQuitMessage.
        c.backend.events.clear();
        c.wnd_proc(1, WM_HOTKEY, QUIT_ON_ESCAPE_ID, 0);
        assert!(c.backend.has("post_quit:0"));
        // WM_ACTIVATE неактивно → фокуса нет; активно → фокус.
        c.backend.events.clear();
        c.wnd_proc(1, WM_ACTIVATE, WA_INACTIVE, 0);
        assert!(!c.backend.has("set_focus"));
        c.wnd_proc(1, WM_ACTIVATE, 1, 0);
        assert!(c.backend.has("set_focus:9"));
    }

    #[test]
    fn ctlcolorstatic_only_for_buffer() {
        let mut c = con(HostType::Normal);
        c.hwnd_buffer = 5;
        c.hbr_edit_background = 77;
        assert_eq!(c.wnd_proc(1, WM_CTLCOLORSTATIC, 100, 5), 77);
        assert!(c.backend.has("bk:100:0x909090"));
        assert!(c
            .backend
            .has(&format!("fg:100:{:#x}", rgb(0xff, 0xff, 0xff))));
        c.backend.events.clear();
        // Чужой контрол → DefWindowProc.
        assert_eq!(c.wnd_proc(1, WM_CTLCOLORSTATIC, 100, 6), 42);
    }

    #[test]
    fn input_line_proc_enter_and_killfocus() {
        let mut c = con(HostType::Dedicated);
        c.hwnd = 3;
        c.hwnd_input_line = 9;
        c.sys_input_line_wnd_proc = 55;
        c.backend.window_text = "look at me".into();

        assert_eq!(c.input_line_proc(9, WM_CHAR, 13, 0), 0);
        assert_eq!(c.console_text, "look at me\n");
        assert_eq!(c.history_lines[0], "look at me");
        assert_eq!(c.backend.window_text, "");
        assert!(c.backend.has("msg:>look at me\n"));

        // Фатальная ошибка → Enter не сабмитится, уходит в CallWindowProc.
        c.host_fatal = true;
        c.backend.window_text = "nope".into();
        c.backend.events.clear();
        assert_eq!(c.input_line_proc(9, WM_CHAR, 13, 0), 43);
        assert!(c.backend.has("callproc:55"));
        assert_eq!(c.console_text, "look at me\n");

        // WM_KILLFOCUS с главного окна → фокус обратно в строку.
        c.backend.events.clear();
        assert_eq!(c.input_line_proc(9, WM_KILLFOCUS, 3, 0), 0);
        assert!(c.backend.has("set_focus:9"));
    }

    #[test]
    fn guards_dedicated_only() {
        let mut n = con(HostType::Normal);
        n.hwnd_buffer = 5;
        n.disable_input();
        n.clear();
        assert!(n.backend.events.is_empty());

        let mut d = con(HostType::Dedicated);
        d.hwnd_button_submit = 7;
        d.hwnd_input_line = 9;
        d.hwnd_buffer = 5;
        d.disable_input();
        assert!(d.backend.has("enable:7:false"));
        assert!(d.backend.has("enable:9:false"));
        d.clear();
        assert!(d.backend.has("sel:5:0:-1"));
        assert!(d.backend.has("replace:5:"));
        assert!(d.backend.has("update:5"));
    }

    #[test]
    fn create_console_nowcon_and_fake_created() {
        // -nowcon: бэкенд не дёргается.
        let mut c = con(HostType::Normal);
        c.create_console(true, "1.0", true);
        assert!(c.backend.events.is_empty());
        assert_eq!(c.hwnd, 0);

        // Создание не удалось (None) → только title выставлен.
        let mut c = con(HostType::Normal);
        c.create_console(false, "1.0", true);
        assert_eq!(c.title, "Xash3D FWGS 1.0");
        assert_eq!(c.hwnd, 0);
        assert!(!c.status);

        // Успех: хэндлы/размеры/статус из бэкенда.
        let mut c = con(HostType::Dedicated);
        c.backend.created = Some(CreatedWindows {
            main: 10,
            buffer: 11,
            input_line: 12,
            button_submit: 13,
            edit_background: 77,
            buffer_font: 78,
            sys_input_line_proc: 55,
            window_width: 641,
            window_height: 393,
        });
        c.create_console(false, "1.0", true);
        assert_eq!(c.hwnd, 10);
        assert_eq!(c.hwnd_input_line, 12);
        assert_eq!(c.sys_input_line_wnd_proc, 55);
        assert_eq!((c.window_width, c.window_height), (641, 393));
        assert!(c.status);
        assert!(c
            .backend
            .has("create:Xash3D FWGS Dedicated Server:System:true"));
    }

    #[test]
    fn show_console_guards_and_toggle() {
        let mut c = con(HostType::Normal);
        // Нет окна → no-op.
        c.show_console(true);
        assert!(c.backend.events.is_empty());
        assert!(!c.status);

        c.hwnd = 10;
        c.hwnd_buffer = 11;
        // Тот же статус → no-op.
        c.show_console(false);
        assert!(c.backend.events.is_empty());
        c.show_console(true);
        assert!(c.status);
        assert!(c.backend.has("show:10:1"));
        assert!(c.backend.has("linescroll:11:65535"));
        c.backend.events.clear();
        c.show_console(true);
        assert!(c.backend.events.is_empty());
        c.show_console(false);
        assert!(c.backend.has(&format!("show:10:{SW_HIDE}")));
    }

    #[test]
    fn destroy_zeroes_handles_and_unregisters_always() {
        let mut c = con(HostType::Dedicated).with_instance(123);
        c.hwnd = 10;
        c.hwnd_buffer = 11;
        c.hwnd_input_line = 12;
        c.hwnd_button_submit = 13;
        c.hbr_edit_background = 77;
        c.hf_buffer_font = 78;
        c.destroy_console();
        assert_eq!(
            (
                c.hwnd,
                c.hwnd_buffer,
                c.hwnd_input_line,
                c.hwnd_button_submit
            ),
            (0, 0, 0, 0)
        );
        assert!(c.backend.has("delete_obj:77"));
        assert!(c.backend.has("delete_obj:78"));
        assert!(c.backend.has("destroy:13"));
        assert!(c.backend.has("destroy:12"));
        assert!(c.backend.has("destroy:11"));
        assert!(c.backend.has("destroy:10"));
        assert!(c.backend.has(&format!("unreg:{SYSCONSOLE}:123")));

        // Без окна: UnregisterClass всё равно вызывается (C-кворк), больше ничего.
        let mut c2 = con(HostType::Normal);
        c2.destroy_console();
        assert_eq!(c2.backend.events, vec![format!("unreg:{SYSCONSOLE}:0")]);
    }

    #[test]
    fn register_hotkeys_and_set_input_text() {
        let mut c = con(HostType::Dedicated);
        c.hwnd = 10;
        c.hwnd_input_line = 12;
        c.register_hotkeys();
        assert!(c.backend.has("set_focus:10"));
        assert!(c
            .backend
            .has(&format!("hotkey:10:{QUIT_ON_ESCAPE_ID}:{VK_ESCAPE}")));

        c.set_input_text("abc");
        assert_eq!(c.backend.window_text, "abc");
        assert!(c.backend.has(&format!("send:12:{EM_SETSEL:#x}:3:-1")));
    }
    // --- REALIZATION: PosixConBackend (Linux FFI) ---

    #[cfg(unix)]
    fn temp_path(name: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("w3b080-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&p);
        p
    }

    #[test]
    #[cfg(unix)]
    fn posix_msg_and_replace_selection_write_via_write_syscall() {
        use std::os::unix::io::AsRawFd as _;
        let path = temp_path("out");
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .unwrap();
        let mut b = PosixConBackend::with_fds(0, file.as_raw_fd());
        b.msg("hello ");
        b.replace_selection(5, "world\n");
        assert_eq!(b.last_error, None);
        drop(b);
        drop(file);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "hello world\n");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    #[cfg(unix)]
    fn posix_read_line_and_byte_via_read_syscall() {
        use std::os::unix::io::AsRawFd as _;
        let path = temp_path("in");
        std::fs::write(&path, "hello\nrest").unwrap();
        let file = std::fs::OpenOptions::new().read(true).open(&path).unwrap();
        let mut b = PosixConBackend::with_fds(file.as_raw_fd(), 1);
        assert_eq!(b.read_line_input().unwrap(), "hello");
        assert_eq!(b.input_line, "hello");
        assert_eq!(b.read_line_input().unwrap(), "rest");
        assert_eq!(b.read_byte().unwrap(), None);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    #[cfg(unix)]
    fn posix_raw_mode_on_non_tty_errs_and_make_raw_is_pure() {
        use std::os::unix::io::AsRawFd as _;
        let path = temp_path("notty");
        std::fs::write(&path, "x").unwrap();
        let file = std::fs::OpenOptions::new().read(true).open(&path).unwrap();
        let mut b = PosixConBackend::with_fds(file.as_raw_fd(), 1);
        assert!(!b.is_tty_input());
        assert_eq!(b.enable_raw_mode(), Err(ConBackendError::Io(ENOTTY)));
        assert_eq!(b.last_error, Some(ConBackendError::Io(ENOTTY)));
        assert!(b.restore_mode().is_ok());

        let mut orig = TermiosState::default();
        orig.c_iflag = u32::MAX;
        orig.c_oflag = u32::MAX;
        orig.c_cflag = 0;
        orig.c_lflag = u32::MAX;
        orig.c_cc[5] = 9;
        orig.c_cc[6] = 9;
        let raw = make_raw_termios(&orig);
        assert_eq!(
            raw.c_iflag,
            u32::MAX & !(BRKINT | ICRNL | INPCK | ISTRIP | IXON)
        );
        assert_eq!(raw.c_oflag, u32::MAX & !OPOST);
        assert_eq!(raw.c_cflag, CS8);
        assert_eq!(raw.c_lflag, u32::MAX & !(ECHO | ICANON | IEXTEN | ISIG));
        assert_eq!((raw.c_cc[5], raw.c_cc[6]), (0, 1));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn posix_input_line_enable_selection_and_unsupported_defaults() {
        let mut b = PosixConBackend::new();
        b.set_window_text(9, "abc");
        assert_eq!(b.get_window_text(9, INPUT_BUFFER_LEN), "abc");
        assert_eq!(b.get_window_text(9, 2), "a");
        assert_eq!(b.get_window_text(9, 0), "");
        b.enable(9, false);
        assert!(!b.input_enabled);
        b.set_selection(5, 0, -1);
        assert_eq!(b.selection, (0, -1));
        assert_eq!(b.send_message(9, EM_SETSEL, 3, -1), 0);
        assert_eq!(b.cursor, 3);

        // Windows-only: нейтральный возврат + записанный Err, без паники.
        assert_eq!(b.create_solid_brush(0x909090), 0);
        assert_eq!(b.last_brush_color, 0x909090);
        assert!(matches!(
            b.last_error,
            Some(ConBackendError::Unsupported(_))
        ));
        let layout = console_layout(HostType::Normal, "1.0");
        assert_eq!(b.create_console_windows(&layout, true), None);
        assert_eq!(b.def_window_proc(1, WM_CREATE, 0, 0), 0);
        assert_eq!(b.call_window_proc(55, 1, WM_CREATE, 0, 0), 0);
        assert_eq!(b.send_message(1, WM_SETTEXT, 0, 0), 0);
        b.set_focus(1);
        b.destroy_window(1);
        b.unregister_class(SYSCONSOLE, 0);
        assert!(matches!(
            b.last_error,
            Some(ConBackendError::Unsupported(_))
        ));
        assert_eq!(b.last_error.as_ref().unwrap().errno(), ENOSYS);

        // Состояния quit/hotkey/цветов/размера — реальные поля бэкенда.
        b.post_quit_message(7);
        assert!(b.quit_requested);
        assert_eq!(b.quit_code, 7);
        b.register_hot_key(1, QUIT_ON_ESCAPE_ID, 0, VK_ESCAPE);
        assert_eq!(b.hotkey, Some((QUIT_ON_ESCAPE_ID, 0, VK_ESCAPE)));
        b.set_bk_color(100, rgb(0x90, 0x90, 0x90));
        b.set_text_color(100, rgb(0xff, 0xff, 0xff));
        assert_eq!(b.bk_color, rgb(0x90, 0x90, 0x90));
        b.show_window(1, SW_HIDE);
        assert!(!b.visible);
        b.line_scroll(5, 0xffff);
        b.scroll_caret(5);
        assert_eq!(b.last_scroll_lines, 0xffff);
        assert_eq!(b.caret_scrolls, 1);
        b.sys_quit();
        assert!(b.quit_requested);
    }

    #[test]
    fn posix_auto_complete_common_prefix() {
        let mut b =
            PosixConBackend::new().with_completions(vec!["sv_cheats".into(), "sv_gravity".into()]);
        assert_eq!(b.auto_complete("sv_"), "sv_");
        assert_eq!(b.auto_complete("sv_c"), "sv_cheats");
        assert_eq!(b.auto_complete("nope"), "nope");
        let mut single = PosixConBackend::new().with_completions(vec!["sv_cheats".into()]);
        assert_eq!(single.auto_complete("sv_"), "sv_cheats");
    }

    #[test]
    #[cfg(unix)]
    fn posix_backend_drives_wincondata_print_and_enter() {
        use std::os::unix::io::AsRawFd as _;
        let path = temp_path("drive");
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .unwrap();
        let mut c = WinConData::new(
            PosixConBackend::with_fds(0, file.as_raw_fd()),
            HostType::Dedicated,
        );
        c.hwnd = 3;
        c.hwnd_buffer = 5;
        c.hwnd_input_line = 9;
        c.print("boot ok\n");
        c.set_input_text("look at me");
        assert_eq!(c.backend.input_line, "look at me");
        assert_eq!(c.input_line_proc(9, WM_CHAR, 13, 0), 0);
        assert_eq!(c.console_text, "look at me\n");
        assert_eq!(c.history_lines[0], "look at me");
        drop(c);
        drop(file);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "boot ok\n>look at me\n"
        );
        let _ = std::fs::remove_file(&path);
    }
}
