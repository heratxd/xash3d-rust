//! W3-B081 — порт `xash3d/game_launch/xash.c` (262 строки): game launcher
//! frontend, который грузит движок (`libxash.*`) и зовёт его `Host_Main`.
//!
//! Граница порта (PASS 1):
//! - РЕАЛЬНО (чистая логика 1-в-1 с C):
//!   - выбор имени библиотеки движка по платформе/`XASH_DEDICATED`
//!     ([`engine_lib_name`], резолв пути Haiku `E_MIRRORDIR`/`extras`);
//!   - сканирование/хранение argv ([`LaunchArgs`]: argc выводится из
//!     списка, массив указателей с NULL-терминатором как в C,
//!     широкие WinMain-аргументы конвертируются в байты);
//!   - порядок `Sys_LoadEngine`: dlopen -> `Host_Main` (фатально) ->
//!     `Host_Shutdown` (не фатально), тексты ошибок C дословно
//!     ([`LaunchError`], буферы 16384/128/1024 с обрезкой как `vsnprintf`/
//!     `strncpy`);
//!   - `Sys_UnloadEngine`: shutdown -> dlclose -> забыть указатели;
//!   - `Sys_ChangeGame`: валидация gamedir (NULL/пустой), проверка
//!     `Host_Shutdown`-экспорта, копирование в буфер 128, unload+load,
//!     повторный `Host_Main(..., true, Sys_ChangeGame)`;
//!   - `Sys_Start`: load -> `Host_Main(argc, argv, GAME_PATH|"valve",
//!     false, shutdown ? Sys_ChangeGame : NULL)` -> unload -> код возврата;
//!   - Haiku-подготовка `main`: `chdir(dirname(argv[0]))`, дефолты
//!     `XASH3D_GAME=valve` / `XASH3D_BASEDIR=cwd` /
//!     `XASH3D_MIRRORDIR=<basedir>/extras` ([`prepare_haiku_env`]).
//! - PLATFORM REALIZATION (Linux/Unix, нативно, без внешних крейтов):
//!   [`NativeEngineLoader`] реально зовёт libc `dlopen(RTLD_NOW)`/`dlsym`/
//!   `dlclose`/`dlerror` (extern-объявления в этом же модуле,
//!   `#[link(name="dl")]` на Linux), [`run_native_main`] собирает argv из
//!   `std::env::args_os` и гонит полный flow `main` -> `Sys_Start` ->
//!   `Host_Main`; SDL/Win message-box репортёры на Unix печатают в stderr.
//! - REALIZATION CLEANUP (W3-B081): паникующих заглушек в коде нет.
//!   [`command_line_to_argv_wide`] на всех платформах собирает
//!   `std::env::args_os` и кодирует в wide ([`encode_wide`]; на Windows —
//!   точный `OsStrExt::encode_wide`, вне Windows — lossy UTF-16);
//!   message-box репортёры вне Unix падают в stderr-фолбэк как финальная
//!   else-ветка C; нативный лоадер вне Unix и [`get_string_last_error`]
//!   дают нейтральные значения (0/пустая строка), трамплин
//!   [`sys_change_game`] — no-op (в C обратный вызов работает через
//!   глобалы `szArgc/szArgv/hEngine`; живое тело —
//!   [`Launcher::sys_change_game`]).
//!
//! Отклонения от C (задокументированы):
//! - Глобалы C (`Xash_Main`, `Xash_Shutdown`, `szGameDir[128]`, `szArgc`,
//!   `szArgv`, `hEngine`) заменены структурой [`Launcher`] с `&mut self`;
//!   хэндл библиотеки и адреса символов — `usize` (0 = NULL), кастинг
//!   адрес -> fn-указатель делается в [`load_engine`] (`unsafe`, контракт
//!   трейта: адрес обязан быть валидным символом этого типа).
//! - `Xash_Error` в C печатает и `exit(1)` из любого места; здесь логика
//!   возвращает [`LaunchError`] с теми же текстами, а [`xash_error`]/
//!   [`exit_with_launch_error`] воспроизводят exit-поведение на границе.
//! - `wcstombs` в WinMain конвертирует в текущую ANSI-кодстраницу Windows;
//!   здесь [`wide_arg_to_bytes`] декодирует UTF-16 с заменой битых суррогатов
//!   и кодирует в UTF-8 (на Windows нужен кодстраничный вариант, см. NEEDS).
//! - Haiku без `XASH3D_MIRRORDIR`: в C `strncpy(path, NULL, ...)` — UB;
//!   здесь [`LaunchError::MissingMirrorDir`].
//!
//! dedup: [`qboolean`]/[`QFALSE`]/[`QTRUE`], fn-типы `pfn*` — минимальные
//! локальные копии из этого же файла (integrator: dedup with types.rs).

#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::collections::HashMap;
use std::ffi::{c_char, c_int, CString, NulError};
use std::os::raw::c_char as raw_c_char;

// ─────────────────────────── dedup: qboolean ───────────────────────────
/// integrator: dedup with types.rs. В C (`xash.c:86`):
/// `typedef enum { false, true } qboolean;` — по ABI `int`, не Rust `bool`.
pub type qboolean = c_int;
/// integrator: dedup with types.rs — `false` из C-enum.
pub const QFALSE: qboolean = 0;
/// integrator: dedup with types.rs — `true` из C-enum.
pub const QTRUE: qboolean = 1;

// ─────────────────────────── константы (xash.c) ───────────────────────────
/// `GAME_PATH` (xash.c:79) — дефолтный каталог игры.
pub const GAME_PATH: &str = "valve";
/// Размер `szGameDir[128]` (xash.c:90); полезных байт — 127 (`strncpy(..., sizeof-1)`).
pub const GAME_DIR_BUFFER_SIZE: usize = 128;
/// Размер `buffer[16384]` в `Xash_Error` (xash.c:97); `vsnprintf` пишет ≤16383 + NUL.
pub const ERROR_BUFFER_SIZE: usize = 16384;
/// Размер `buf[1024]` в `GetStringLastError` (xash.c:117).
pub const WIN_ERROR_BUFFER_SIZE: usize = 1024;
/// Заголовок сообщения об ошибке (xash.c:105,107).
pub const XASH_ERROR_TITLE: &str = "Xash Error";
/// Экспорт движка, обязательный (xash.c:142).
pub const HOST_MAIN_SYMBOL: &str = "Host_Main";
/// Экспорт движка, необязательный (xash.c:148).
pub const HOST_SHUTDOWN_SYMBOL: &str = "Host_Shutdown";

/// Haiku env (xash.c:48-50).
pub const E_GAME: &str = "XASH3D_GAME";
/// Haiku env (xash.c:49).
pub const E_BASEDIR: &str = "XASH3D_BASEDIR";
/// Haiku env (xash.c:50).
pub const E_MIRRORDIR: &str = "XASH3D_MIRRORDIR";

// ─────────────────── fn-типы движка (xash.c:81-83) ───────────────────
/// C: `typedef void (*pfnChangeGame)(const char *progname);`
pub type ChangeGameFn = unsafe extern "C" fn(*const c_char);
/// C: `typedef int (*pfnInit)(int, char **, const char *, int, pfnChangeGame);`
/// NULL-колбэк в C — `Option<ChangeGameFn>` в Rust.
pub type InitFn =
    unsafe extern "C" fn(c_int, *mut *mut c_char, *const c_char, qboolean, Option<ChangeGameFn>) -> c_int;
/// C: `typedef void (*pfnShutdown)(void);`
pub type ShutdownFn = unsafe extern "C" fn();
/// Точная сигнатура экспорта движка из `engine/common/host.c:1238`:
/// `int Host_Main(int argc, const char **argv, const char *progname,
/// int bChangeGame, pfnChangeGame func)`.
/// PLATFORM REALIZATION: по ABI совпадает с [`InitFn`] из `xash.c:82`
/// (`char**` vs `const char**` — только квалификация const, биты те же);
/// [`InitFn`] сохранён как был (PASS1-API), а нативный путь резолвит
/// `Host_Main` именно как `HostMainFn` (см. [`LoadedEngine::host_main`]).
pub type HostMainFn = unsafe extern "C" fn(
    c_int,
    *const *const c_char,
    *const c_char,
    c_int,
    Option<ChangeGameFn>,
) -> c_int;
/// integrator: dedup with types.rs — то же, что [`ChangeGameFn`].
pub type pfnChangeGame = ChangeGameFn;
/// integrator: dedup with types.rs — то же, что [`InitFn`].
pub type pfnInit = InitFn;
/// integrator: dedup with types.rs — то же, что [`ShutdownFn`].
pub type pfnShutdown = ShutdownFn;

// ─────────────────── имя библиотеки движка (xash.c:27-63) ───────────────────
/// Платформа из `#ifdef`-веток xash.c:27-65.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnginePlatform {
    /// `__APPLE__`: `libxash.dylib`.
    Apple,
    /// `__unix__`: `libxash.so`.
    Unix,
    /// `__HAIKU__`: `libxash.so`, путь — через `XASH3D_MIRRORDIR`.
    Haiku,
    /// `_WIN32`: `xash_sdl.dll` / `xash_dedicated.dll`.
    Windows,
}

/// Платформа текущей сборки (аналог `#ifdef`-выбора в xash.c:27-65).
pub const fn current_engine_platform() -> EnginePlatform {
    if cfg!(target_os = "macos") {
        EnginePlatform::Apple
    } else if cfg!(windows) {
        EnginePlatform::Windows
    } else if cfg!(target_os = "haiku") {
        EnginePlatform::Haiku
    } else {
        EnginePlatform::Unix
    }
}

/// `XASHLIB` из xash.c:30/36/45/60-62. `dedicated` — ветка
/// `#ifdef XASH_DEDICATED` (только для Windows; на прочих платформах
/// игнор, как в C).
pub const fn engine_lib_name(platform: EnginePlatform, dedicated: bool) -> &'static str {
    match platform {
        EnginePlatform::Apple => "libxash.dylib",
        EnginePlatform::Unix | EnginePlatform::Haiku => "libxash.so",
        EnginePlatform::Windows => {
            if dedicated {
                "xash_dedicated.dll"
            } else {
                "xash_sdl.dll"
            }
        }
    }
}

/// `XASHLIB` для платформы текущей сборки (не dedicated).
pub const XASHLIB: &str = engine_lib_name(current_engine_platform(), false);

// ─────────────────── ошибки (тексты — дословно из xash.c) ───────────────────
/// Ошибка запуска; `Display` — те же строки, что печатал `Xash_Error`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchError {
    /// `Unable to load the <XASHLIB>: <dlerror>` (xash.c:139).
    LoadFailed { lib: &'static str, source: String },
    /// `<XASHLIB> missed 'Host_Main' export: <dlerror>` (xash.c:144).
    MissingHostMain { lib: &'static str, source: String },
    /// `Sys_ChangeGame: NULL gamedir` (xash.c:163) — progname None/пустой.
    NullGameDir,
    /// `Sys_ChangeGame: missed 'Host_Shutdown' export\n` (xash.c:166;
    /// `\n` в конце — как в C-строке).
    MissingHostShutdown,
    /// Haiku: `XASH3D_MIRRORDIR` не задан (в C — `strncpy` от NULL, UB).
    MissingMirrorDir,
    /// Аргумент/путь содержит NUL-байт — `CString` отказал.
    InvalidArgument(String),
}

impl std::fmt::Display for LaunchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LaunchError::LoadFailed { lib, source } => {
                write!(f, "Unable to load the {}: {}", lib, source)
            }
            LaunchError::MissingHostMain { lib, source } => {
                write!(f, "{} missed 'Host_Main' export: {}", lib, source)
            }
            LaunchError::NullGameDir => write!(f, "Sys_ChangeGame: NULL gamedir"),
            LaunchError::MissingHostShutdown => {
                write!(f, "Sys_ChangeGame: missed 'Host_Shutdown' export\n")
            }
            LaunchError::MissingMirrorDir => {
                write!(f, "Sys_LoadEngine: {} is not set", E_MIRRORDIR)
            }
            LaunchError::InvalidArgument(msg) => write!(f, "{}", msg),
        }
    }
}

impl std::error::Error for LaunchError {}

impl From<NulError> for LaunchError {
    fn from(e: NulError) -> Self {
        LaunchError::InvalidArgument(e.to_string())
    }
}

/// Обрезка как `vsnprintf(buf, cap)`: максимум `cap-1` байт + NUL-резерв,
/// по границе символа (в C обрезанный посреди UTF-8 байт остался бы как есть).
fn truncate_to_buffer(s: &str, cap_incl_nul: usize) -> String {
    let max = cap_incl_nul.saturating_sub(1);
    if s.len() <= max {
        return s.to_owned();
    }
    let mut end = max;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_owned()
}

/// Сообщение `Xash_Error` после `vsnprintf`: обрезка до 16383 байт (xash.c:97-101).
pub fn format_xash_error(message: &str) -> String {
    truncate_to_buffer(message, ERROR_BUFFER_SIZE)
}

/// Репортёр ошибок: SDL-ветка/`MessageBoxA`-ветка/`fprintf(stderr)` (xash.c:104-110).
pub trait ErrorReporter {
    /// Показать ошибку с заголовком [`XASH_ERROR_TITLE`].
    fn show_error(&self, title: &str, message: &str);
}

/// Финальный else-путь C: `fprintf(stderr, "Xash Error: %s\n", buffer)`.
pub struct StderrReporter;

impl ErrorReporter for StderrReporter {
    fn show_error(&self, _title: &str, message: &str) {
        eprintln!("Xash Error: {}", format_xash_error(message));
    }
}

/// SDL-ветка (`SDL_ShowSimpleMessageBox`, xash.c:105).
/// PLATFORM REALIZATION: SDL не линкуется (без внешних крейтов) —
/// репортёр на всех платформах печатает в stderr
/// (`<title>: <message>`, title обычно `Xash Error`), т.е. финальный
/// else-путь C (xash.c:109). REALIZATION CLEANUP: нейтральный фолбэк
/// вместо паники и на не-Unix.
pub struct SdlMessageBoxReporter;

impl ErrorReporter for SdlMessageBoxReporter {
    fn show_error(&self, title: &str, message: &str) {
        eprintln!("{}: {}", title, format_xash_error(message));
    }
}

/// Win32-ветка (`MessageBoxA(..., MB_OK)`, xash.c:107).
/// PLATFORM REALIZATION: WinAPI не линкуется — печать в stderr на всех
/// платформах, как [`SdlMessageBoxReporter`] (финальный else-путь C).
pub struct WinMessageBoxReporter;

impl ErrorReporter for WinMessageBoxReporter {
    fn show_error(&self, title: &str, message: &str) {
        eprintln!("{}: {}", title, format_xash_error(message));
    }
}

/// `Xash_Error` как функция границы: репортёр + `exit(1)` (xash.c:111).
/// Логика запуска сюда не ходит — она возвращает [`LaunchError`].
pub fn xash_error_with<R: ErrorReporter + ?Sized>(reporter: &R, message: &str) -> ! {
    reporter.show_error(XASH_ERROR_TITLE, &format_xash_error(message));
    std::process::exit(1);
}

/// `Xash_Error` stderr-варианта (путь без SDL/Win32).
pub fn xash_error(message: &str) -> ! {
    xash_error_with(&StderrReporter, message)
}

/// Превратить [`LaunchError`] в поведение `Xash_Error` (печать + exit 1).
pub fn exit_with_launch_error(err: &LaunchError) -> ! {
    xash_error(&err.to_string())
}

// ─────────────────── argv: сканирование и хранение ───────────────────
/// Аналог глобал `szArgc`/`szArgv` (xash.c:91-92): аргументы как `CString`
/// (те же байты, что в `char**` C), argc производен от числа аргументов.
#[derive(Debug, Clone, Default)]
pub struct LaunchArgs {
    argv: Vec<CString>,
}

impl LaunchArgs {
    pub fn new() -> Self {
        Self::default()
    }

    /// Сканирование `&[String]` (аналог передачи `argc/argv` в `main`,
    /// xash.c:193-196). `Err`, если строка содержит NUL (в настоящем
    /// `char**` от ОС NUL внутри строки быть не может по построению).
    pub fn from_strings(args: &[String]) -> Result<Self, NulError> {
        let mut argv = Vec::with_capacity(args.len());
        for a in args {
            argv.push(CString::new(a.as_str())?);
        }
        Ok(Self { argv })
    }

    /// Свободная форма [`LaunchArgs::from_strings`] («arg scanning»).
    pub fn scan(args: &[String]) -> Result<Self, NulError> {
        Self::from_strings(args)
    }

    /// Из байтовых аргументов: каждый режется на первом NUL (C-строка).
    pub fn from_byte_args(args: Vec<Vec<u8>>) -> Self {
        let argv = args
            .into_iter()
            .map(|mut b| {
                if let Some(pos) = b.iter().position(|&c| c == 0) {
                    b.truncate(pos);
                }
                // После обрезки на первом NUL CString отказать не может.
                CString::new(b).unwrap_or_default()
            })
            .collect();
        Self { argv }
    }

    /// Из OS-аргументов процесса (`std::env::args_os`): на Unix байты как
    /// есть (`OsStrExt`), иначе lossy-строка.
    pub fn from_os_args<I>(args: I) -> Self
    where
        I: IntoIterator<Item = std::ffi::OsString>,
    {
        let bytes: Vec<Vec<u8>> = args
            .into_iter()
            .map(|a| {
                #[cfg(unix)]
                {
                    use std::os::unix::ffi::OsStrExt;
                    a.as_os_str().as_bytes().to_vec()
                }
                #[cfg(not(unix))]
                {
                    a.to_string_lossy().into_owned().into_bytes()
                }
            })
            .collect();
        Self::from_byte_args(bytes)
    }

    /// `szArgc` (xash.c:91).
    pub fn argc(&self) -> c_int {
        self.argv.len().min(c_int::MAX as usize) as c_int
    }

    /// Число аргументов.
    pub fn len(&self) -> usize {
        self.argv.len()
    }

    pub fn is_empty(&self) -> bool {
        self.argv.is_empty()
    }

    /// Аргументы строками (lossy UTF-8) — для логов/тестов.
    pub fn strings(&self) -> Vec<String> {
        self.argv
            .iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect()
    }

    /// Массив `char**` как в C: указатели на `CString`-буферы + финальный
    /// NULL (OS argv и WinMain-`calloc(szArgc+1, ...)` в xash.c:243).
    /// Живучесть указателей гарантирует сам [`LaunchArgs`]; локальный
    /// `Vec` надо держать живым на время вызова `Host_Main`.
    pub fn argv_pointers(&self) -> Vec<*mut raw_c_char> {
        let mut ptrs: Vec<*mut raw_c_char> =
            self.argv.iter().map(|s| s.as_ptr() as *mut raw_c_char).collect();
        ptrs.push(std::ptr::null_mut());
        ptrs
    }
}

/// Сканирование аргументов строк (свободная форма; xash.c:193-196).
pub fn scan_args(args: &[String]) -> Result<LaunchArgs, NulError> {
    LaunchArgs::from_strings(args)
}

/// Один широкий аргумент WinMain -> байты: до первого U+0000, UTF-16
/// decode (битые суррогаты -> U+FFFD), UTF-8 encode. В C здесь `wcstombs`
/// в ANSI-кодстраницу (xash.c:247-249) — отклонение задокументировано.
pub fn wide_arg_to_bytes(wide: &[u16]) -> Vec<u8> {
    let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end]).into_bytes()
}

/// Конверсия всех WinMain-аргументов (`LPWSTR*` -> `char**`, xash.c:245-250).
pub fn wide_args_to_launch_args(wide_args: &[Vec<u16>]) -> LaunchArgs {
    LaunchArgs::from_byte_args(wide_args.iter().map(|w| wide_arg_to_bytes(w)).collect())
}

// ─────────────────── загрузчик движка (dlopen за трейтом) ───────────────────
/// Абстракция `dlmount`/`dlsym`/`dlclose`/`dlerror` (xash.c:31/37/52-55).
/// Хэндл — `usize`, 0 = NULL; адрес символа — тоже `usize`, 0 = NULL.
/// Контракт: возвращаемый адрес обязан быть валидным указателем на
/// функцию соответствующего типа (см. [`load_engine`]).
pub trait EngineLoader {
    /// `dlopen(path, RTLD_NOW)` / `LoadLibraryA(path)`; 0 при неудаче.
    fn dlopen(&self, path: &str) -> usize;
    /// `dlsym(handle, name)` / `GetProcAddress(handle, name)`; 0 если нет.
    fn dlsym(&self, handle: usize, symbol: &str) -> usize;
    /// `dlclose(handle)` / `FreeLibrary(handle)`.
    fn dlclose(&self, handle: usize);
    /// Текст последней ошибки динамического загрузчика.
    fn dlerror(&self) -> String;
}

/// Нативный загрузчик.
/// PLATFORM REALIZATION: на Unix — настоящие libc `dlopen`/`dlsym`/
/// `dlclose`/`dlerror` (см. `native_dl` ниже; ноль внешних крейтов).
/// REALIZATION CLEANUP: вне Unix — нейтральный фолбэк без паники
/// (`dlopen`/`dlsym` -> 0, `dlclose` — no-op, `dlerror` — пустая строка;
/// вызывающий увидит обычный `LoadFailed`/`MissingHostMain`).
pub struct NativeEngineLoader;

/// Реальные `dl*` из libc (glibc >= 2.34 держит их в самом libc;
/// `#[link(name = "dl")]` на Linux всё равно резолвится — линкер берёт
/// символы из libc). Объявления пишем сами, внешних крейтов (libloading
/// и т.п.) нет.
#[cfg(unix)]
mod native_dl {
    use std::ffi::{c_int, c_void, CStr, CString};

    /// `RTLD_NOW` (Linux/macOS/BSD — 2), как `dlmount(x)=dlopen(x, RTLD_NOW)`
    /// в xash.c:31/37/46. `RTLD_LOCAL` = 0 — по умолчанию.
    pub const RTLD_NOW: c_int = 2;

    // Вложенный модуль: иначе extern `dlopen` и обёртка `dlopen` ниже
    // делили бы одно пространство имён.
    mod ffi {
        use std::ffi::{c_char, c_int, c_void};

        #[cfg_attr(target_os = "linux", link(name = "dl"))]
        extern "C" {
            pub fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
            pub fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
            pub fn dlclose(handle: *mut c_void) -> c_int;
            pub fn dlerror() -> *mut c_char;
        }
    }

    /// `dlopen(path, RTLD_NOW)`; хэндл как `usize` (0 = NULL). Путь с
    /// внутренним NUL в `CString` не влазит -> 0 (как NULL в C недостижимо).
    pub fn dlopen(path: &str) -> usize {
        let cpath = match CString::new(path) {
            Ok(p) => p,
            Err(_) => return 0,
        };
        let handle = unsafe { ffi::dlopen(cpath.as_ptr(), RTLD_NOW) };
        handle as usize
    }

    /// `dlsym(handle, symbol)`; адрес как `usize` (0 = NULL/нет символа).
    /// Перед вызовом сбрасываем pending-ошибку через `dlerror()`, чтобы
    /// последующий [`dlerror`] отличал «символ не найден» от стейла
    /// предыдущего необязательного лукапа (`Host_Shutdown`).
    pub fn dlsym(handle: usize, symbol: &str) -> usize {
        if handle == 0 {
            return 0;
        }
        let csym = match CString::new(symbol) {
            Ok(s) => s,
            Err(_) => return 0,
        };
        unsafe {
            let _ = ffi::dlerror(); // clear pending error
            ffi::dlsym(handle as *mut c_void, csym.as_ptr()) as usize
        }
    }

    /// `dlclose(handle)`; 0-хэндл игнорируется, код возврата не проверяем
    /// (как в C `Sys_UnloadEngine`).
    pub fn dlclose(handle: usize) {
        if handle != 0 {
            unsafe {
                let _ = ffi::dlclose(handle as *mut c_void);
            }
        }
    }

    /// Текст последней ошибки загрузчика; копия до следующего `dl*`-вызова.
    /// Нет ошибки (NULL) -> пустая строка.
    pub fn dlerror() -> String {
        let ptr = unsafe { ffi::dlerror() };
        if ptr.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned()
        }
    }
}

#[cfg(unix)]
impl EngineLoader for NativeEngineLoader {
    fn dlopen(&self, path: &str) -> usize {
        native_dl::dlopen(path)
    }
    fn dlsym(&self, handle: usize, symbol: &str) -> usize {
        native_dl::dlsym(handle, symbol)
    }
    fn dlclose(&self, handle: usize) {
        native_dl::dlclose(handle)
    }
    fn dlerror(&self) -> String {
        native_dl::dlerror()
    }
}

#[cfg(not(unix))]
impl EngineLoader for NativeEngineLoader {
    fn dlopen(&self, _path: &str) -> usize {
        0
    }
    fn dlsym(&self, _handle: usize, _symbol: &str) -> usize {
        0
    }
    fn dlclose(&self, _handle: usize) {}
    fn dlerror(&self) -> String {
        String::new()
    }
}

/// Свободная форма нативного `dlopen` (на Unix — реальный libc-вызов;
/// вне Unix — нейтральный 0 от [`NativeEngineLoader`]).
pub fn dlopen_native(path: &str) -> usize {
    NativeEngineLoader.dlopen(path)
}

/// Свободная форма нативного `dlsym` (на Unix — реальный libc-вызов;
/// вне Unix — нейтральный 0 от [`NativeEngineLoader`]).
pub fn dlsym_native(handle: usize, symbol: &str) -> usize {
    NativeEngineLoader.dlsym(handle, symbol)
}

/// Свободная форма нативного `dlclose` (на Unix — реальный libc-вызов;
/// вне Unix — no-op от [`NativeEngineLoader`]).
pub fn dlclose_native(handle: usize) {
    NativeEngineLoader.dlclose(handle)
}

/// Свободная форма нативного `dlerror` (на Unix — реальный libc-вызов;
/// вне Unix — пустая строка от [`NativeEngineLoader`]).
pub fn dlerror_native() -> String {
    NativeEngineLoader.dlerror()
}

/// Загруженный движок: `hEngine` + `Xash_Main`/`Xash_Shutdown` (xash.c:88-93).
#[derive(Debug, Clone, Copy)]
pub struct LoadedEngine {
    /// Хэндл библиотеки (`HINSTANCE`/`void*` в C); 0 = NULL.
    pub handle: usize,
    /// `Host_Main` (обязательный экспорт).
    pub main: InitFn,
    /// `Host_Shutdown` (необязательный экспорт; None = символа нет).
    pub shutdown: Option<ShutdownFn>,
}

impl LoadedEngine {
    /// Есть ли экспорт `Host_Shutdown` (гейт колбэка `Sys_ChangeGame`).
    pub fn has_shutdown(&self) -> bool {
        self.shutdown.is_some()
    }

    /// Тот же `Host_Main`, но в точной сигнатуре `host.c:1238`
    /// ([`HostMainFn`]: `*const *const c_char` argv). По ABI идентичен
    /// [`InitFn`] — каст только переинтерпретирует квалификацию const.
    pub fn host_main(&self) -> HostMainFn {
        unsafe { std::mem::transmute::<InitFn, HostMainFn>(self.main) }
    }
}

// SAFETY (load_engine): адрес от dlsym трактуется как fn-указатель —
// контракт EngineLoader. Размер fn-указателя == размеру usize на
// поддерживаемых платформах; transmute ловит mismatch на компиляции.
unsafe fn cast_init(addr: usize) -> InitFn {
    std::mem::transmute::<usize, InitFn>(addr)
}

unsafe fn cast_shutdown(addr: usize) -> ShutdownFn {
    std::mem::transmute::<usize, ShutdownFn>(addr)
}

/// `Sys_LoadEngine` (xash.c:127-149) поверх трейта, путь и имя либы —
/// раздельно (Haiku грузит `<mirror>/libxash.so`, а ошибки в C именуют
/// саму `XASHLIB`). `Host_Main` обязателен, `Host_Shutdown` — нет.
/// Отличие: в C при отсутствии `Host_Main` процесс умирает в `Xash_Error`
/// (хэндл не закрывается); здесь — `Err`, закрытие/`exit` — на вызывающем.
pub fn load_engine<L: EngineLoader + ?Sized>(
    loader: &L,
    load_path: &str,
    lib_name: &'static str,
) -> Result<LoadedEngine, LaunchError> {
    let handle = loader.dlopen(load_path);
    if handle == 0 {
        return Err(LaunchError::LoadFailed {
            lib: lib_name,
            source: loader.dlerror(),
        });
    }
    let main_addr = loader.dlsym(handle, HOST_MAIN_SYMBOL);
    if main_addr == 0 {
        return Err(LaunchError::MissingHostMain {
            lib: lib_name,
            source: loader.dlerror(),
        });
    }
    // Не фатально: без Host_Shutdown просто не сработает change game.
    let shutdown_addr = loader.dlsym(handle, HOST_SHUTDOWN_SYMBOL);
    let shutdown = if shutdown_addr == 0 {
        None
    } else {
        Some(unsafe { cast_shutdown(shutdown_addr) })
    };
    Ok(LoadedEngine {
        handle,
        main: unsafe { cast_init(main_addr) },
        shutdown,
    })
}

/// `Sys_UnloadEngine` (xash.c:151-158): shutdown (если есть) -> dlclose
/// (если хэндл ненулевой); владение забирается, «зануление» = drop.
pub fn unload_engine<L: EngineLoader + ?Sized>(loader: &L, engine: LoadedEngine) {
    if let Some(shutdown) = engine.shutdown {
        unsafe { shutdown() };
    }
    if engine.handle != 0 {
        loader.dlclose(engine.handle);
    }
}

// ─────────────────── gamedir: валидация и буфер 128 ───────────────────
/// Проверка аргумента `Sys_ChangeGame` (xash.c:162-163): None или пустой
/// начальный байт (`!progname[0]`) — ошибка; C-строка кончается на NUL.
pub fn validate_change_game_arg(progname: Option<&str>) -> Result<&str, LaunchError> {
    match progname {
        Some(p) if !p.is_empty() => Ok(match p.find('\0') {
            Some(i) => &p[..i],
            None => p,
        }),
        _ => Err(LaunchError::NullGameDir),
    }
}

/// Копирование в `szGameDir[128]` (xash.c:168): до первого NUL, обрезка
/// до 127 байт по границе символа (`strncpy(..., sizeof-1)`).
pub fn truncate_game_dir(progname: &str) -> String {
    let end = progname.find('\0').unwrap_or(progname.len());
    truncate_to_buffer(&progname[..end], GAME_DIR_BUFFER_SIZE)
}

// ─────────────────── Haiku: пути и подготовка env ───────────────────
/// POSIX `dirname` (xash.c:200): каталог пути; `""`/без `/` -> `"."`,
/// корень -> `"/"`, хвостовые `/` игнорируются.
pub fn posix_dirname(path: &str) -> &str {
    if path.is_empty() {
        return ".";
    }
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        return "/";
    }
    match trimmed.rfind('/') {
        None => ".",
        Some(0) => "/",
        Some(i) => {
            let dir = trimmed[..i].trim_end_matches('/');
            if dir.is_empty() {
                "/"
            } else {
                dir
            }
        }
    }
}

/// Haiku-путь движка (xash.c:131-133): `<E_MIRRORDIR>/<XASHLIB>`.
pub fn haiku_engine_path(mirror_dir: &str, lib_name: &str) -> String {
    format!("{}/{}", mirror_dir.trim_end_matches('/'), lib_name)
}

/// Haiku-mirror каталог (xash.c:226-227): `<basedir>/extras`.
pub fn haiku_extras_path(basedir: &str) -> String {
    format!("{}/extras", basedir.trim_end_matches('/'))
}

/// Итог Haiku-подготовки `main` (xash.c:202-229).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HaikuEnv {
    /// `XASH3D_GAME` (дефолт `valve`).
    pub game: String,
    /// `XASH3D_BASEDIR` (дефолт — cwd после `chdir(dirname(argv[0]))`).
    pub basedir: String,
    /// `XASH3D_MIRRORDIR` (дефолт `<basedir>/extras`).
    pub mirror_dir: String,
}

/// Чистая часть Haiku `main` (xash.c:203-229): недостающие env получают
/// дефолты, заданные сохраняются. `cwd` — после `chdir(dirname(argv0))`.
/// Тонкость C сохранена: mirror-дефолт строится от *эффективного*
/// basedir (только что выставленного дефолта, если basedir отсутствовал).
pub fn prepare_haiku_env(
    cwd: &str,
    existing_game: Option<&str>,
    existing_basedir: Option<&str>,
    existing_mirror: Option<&str>,
) -> HaikuEnv {
    let game = existing_game.unwrap_or(GAME_PATH).to_owned();
    let basedir = existing_basedir.unwrap_or(cwd).to_owned();
    let mirror_dir = existing_mirror
        .map(|s| s.to_owned())
        .unwrap_or_else(|| haiku_extras_path(&basedir));
    HaikuEnv {
        game,
        basedir,
        mirror_dir,
    }
}

/// Процессная часть Haiku `main`: `chdir(dirname(argv[0]))`, чтение env,
/// `setenv` только отсутствующих (xash.c:200-229). Ошибки `chdir`
/// игнорируются, как в C (возврат не проверяется).
pub fn prepare_haiku_from_process(argv0: &str) -> HaikuEnv {
    let _ = std::env::set_current_dir(posix_dirname(argv0));
    let cwd = std::env::current_dir()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let env = prepare_haiku_env(
        &cwd,
        std::env::var(E_GAME).ok().as_deref(),
        std::env::var(E_BASEDIR).ok().as_deref(),
        std::env::var(E_MIRRORDIR).ok().as_deref(),
    );
    for (key, value) in [
        (E_GAME, &env.game),
        (E_BASEDIR, &env.basedir),
        (E_MIRRORDIR, &env.mirror_dir),
    ] {
        if std::env::var(key).is_err() {
            std::env::set_var(key, value);
        }
    }
    env
}

// ─────────────────── Launcher (глобалы C -> структура) ───────────────────
/// Состояние лаунчера: лоадер, платформа, argv, `szGameDir`, загруженный
/// движок и Haiku-env поля. Заменяет file-scope статики xash.c:88-93.
pub struct Launcher<L: EngineLoader> {
    loader: L,
    platform: EnginePlatform,
    dedicated: bool,
    args: LaunchArgs,
    game_dir: String,
    engine: Option<LoadedEngine>,
    haiku_game: Option<String>,
    haiku_mirror_dir: Option<String>,
}

impl<L: EngineLoader> Launcher<L> {
    /// Лаунчер под платформу текущей сборки, не dedicated.
    pub fn new(loader: L, args: LaunchArgs) -> Self {
        Self::with_options(loader, args, current_engine_platform(), false)
    }

    pub fn with_options(loader: L, args: LaunchArgs, platform: EnginePlatform, dedicated: bool) -> Self {
        Self {
            loader,
            platform,
            dedicated,
            args,
            game_dir: String::new(),
            engine: None,
            haiku_game: None,
            haiku_mirror_dir: None,
        }
    }

    pub fn loader(&self) -> &L {
        &self.loader
    }

    pub fn platform(&self) -> EnginePlatform {
        self.platform
    }

    pub fn args(&self) -> &LaunchArgs {
        &self.args
    }

    /// Текущее содержимое `szGameDir` (после `sys_change_game`).
    pub fn game_dir(&self) -> &str {
        &self.game_dir
    }

    /// Загружена ли библиотека движка.
    pub fn is_loaded(&self) -> bool {
        self.engine.is_some()
    }

    /// Есть ли загруженный `Host_Shutdown`.
    pub fn has_shutdown_export(&self) -> bool {
        self.engine.map_or(false, |e| e.has_shutdown())
    }

    /// `XASHLIB` для этой конфигурации.
    pub fn lib_name(&self) -> &'static str {
        engine_lib_name(self.platform, self.dedicated)
    }

    /// Применить Haiku-env (результат [`prepare_haiku_env`]).
    pub fn apply_haiku_env(&mut self, env: &HaikuEnv) {
        self.haiku_game = Some(env.game.clone());
        self.haiku_mirror_dir = Some(env.mirror_dir.clone());
    }

    /// Путь загрузки: Haiku — `<mirror>/<XASHLIB>`, иначе просто `XASHLIB`
    /// (xash.c:129-137). None только на Haiku без mirror.
    pub fn load_path(&self) -> Result<String, LaunchError> {
        match self.platform {
            EnginePlatform::Haiku => match &self.haiku_mirror_dir {
                Some(mirror) => Ok(haiku_engine_path(mirror, self.lib_name())),
                None => Err(LaunchError::MissingMirrorDir),
            },
            _ => Ok(self.lib_name().to_owned()),
        }
    }

    /// `Sys_LoadEngine` методом (xash.c:127-149).
    pub fn sys_load_engine(&mut self) -> Result<(), LaunchError> {
        let lib = self.lib_name();
        let path = self.load_path()?;
        self.engine = Some(load_engine(&self.loader, &path, lib)?);
        Ok(())
    }

    /// `Sys_UnloadEngine` методом (xash.c:151-158).
    pub fn sys_unload_engine(&mut self) {
        if let Some(engine) = self.engine.take() {
            unload_engine(&self.loader, engine);
        }
    }

    /// Колбэк, который передаётся в `Host_Main`: `Sys_ChangeGame`, если
    /// есть `Host_Shutdown`, иначе NULL (xash.c:182).
    fn change_game_callback(engine: &LoadedEngine) -> Option<ChangeGameFn> {
        if engine.has_shutdown() {
            Some(sys_change_game as ChangeGameFn)
        } else {
            None
        }
    }

    /// `Sys_Start` (xash.c:176-190): load, `Host_Main(argc, argv, game,
    /// false, cb)`, unload, вернуть код. Haiku-игра — из `XASH3D_GAME`
    /// (после [`prepare_haiku_env`]; без него — фолбэк `GAME_PATH`: в C
    /// `main` Haiku всегда выставляет дефолт до `Sys_Start`).
    pub fn sys_start(&mut self) -> Result<c_int, LaunchError> {
        self.sys_load_engine()?;
        let engine = self.engine.as_ref().unwrap();
        let main_fn = engine.main;
        let callback = Self::change_game_callback(engine);
        let game = match self.platform {
            EnginePlatform::Haiku => self
                .haiku_game
                .clone()
                .unwrap_or_else(|| GAME_PATH.to_owned()),
            _ => GAME_PATH.to_owned(),
        };
        let game_c = CString::new(game)?;
        let mut argv_ptrs = self.args.argv_pointers();
        let ret = unsafe {
            main_fn(
                self.args.argc(),
                argv_ptrs.as_mut_ptr(),
                game_c.as_ptr(),
                QFALSE,
                callback,
            )
        };
        self.sys_unload_engine();
        Ok(ret)
    }

    /// `Sys_ChangeGame` методом (xash.c:160-174): валидация -> проверка
    /// `Host_Shutdown` -> `szGameDir = progname` (обрезка 127) ->
    /// unload -> load -> `Host_Main(argc, argv, szGameDir, true,
    /// Sys_ChangeGame)`. После вызова движок остаётся загруженным
    /// (в C unload после этого вызова нет — как и здесь).
    pub fn sys_change_game(&mut self, progname: Option<&str>) -> Result<c_int, LaunchError> {
        let prog = validate_change_game_arg(progname)?;
        if !self.has_shutdown_export() {
            return Err(LaunchError::MissingHostShutdown);
        }
        self.game_dir = truncate_game_dir(prog);
        self.sys_unload_engine();
        self.sys_load_engine()?;
        let engine = self.engine.as_ref().unwrap();
        let main_fn = engine.main;
        let callback = Self::change_game_callback(engine);
        let game_c = CString::new(self.game_dir.clone())?;
        let mut argv_ptrs = self.args.argv_pointers();
        let ret = unsafe {
            main_fn(
                self.args.argc(),
                argv_ptrs.as_mut_ptr(),
                game_c.as_ptr(),
                QTRUE,
                callback,
            )
        };
        Ok(ret)
    }
}

/// Свободная форма `Sys_ChangeGame` (xash.c:160-174) — тело целиком в
/// [`Launcher::sys_change_game`]; этот вызов — то, на что должен
/// делегировать трамплин [`sys_change_game`] при подключении глобал.
pub fn sys_change_game_with<L: EngineLoader>(
    launcher: &mut Launcher<L>,
    progname: Option<&str>,
) -> Result<c_int, LaunchError> {
    launcher.sys_change_game(progname)
}

/// Трамплин `Sys_ChangeGame` как `pfnChangeGame` (xash.c:160,173,182):
/// в C это та же функция, работающая через глобалы. Здесь глобал-
/// состояния нет, поэтому REALIZATION CLEANUP: нейтральный no-op
/// (без паники) — интегратор подключает thread-local/глобальный
/// [`Launcher`] и делегирует в [`Launcher::sys_change_game`]
/// (конвертируя `*const c_char`); живое тело — тот метод.
pub unsafe extern "C" fn sys_change_game(_progname: *const raw_c_char) {}

/// Тело `main` без платформенной подготовки (xash.c:193-196,233):
/// сохранить argv -> `Sys_Start`. Haiku-подготовку ([`prepare_haiku_from_process`])
/// и `apply_haiku_env` вызывающий делает до этого.
pub fn run_main<L: EngineLoader>(launcher: &mut Launcher<L>) -> Result<c_int, LaunchError> {
    launcher.sys_start()
}

/// Удобная обёртка: создать лаунчер из лоадера и аргументов и стартануть.
pub fn run_with_args<L: EngineLoader>(loader: L, args: LaunchArgs) -> Result<c_int, LaunchError> {
    Launcher::new(loader, args).sys_start()
}

/// PLATFORM REALIZATION: полный нативный flow `main` (xash.c:193-233) ->
/// `Sys_Start` (xash.c:176-190) -> `Sys_LoadEngine` (dlopen имени либы по
/// [`current_engine_platform`]/dedicated-правилам [`engine_lib_name`],
/// dlsym `Host_Main`, необязательный `Host_Shutdown`) -> вызов `Host_Main`
/// с argc/argv, собранными из переданных OS-аргументов (`CString`-
/// конверсия в [`LaunchArgs::from_os_args`]) -> `Sys_UnloadEngine`.
/// Возвращает код возврата `Host_Main`; ошибка загрузки — [`LaunchError`]
/// (в C это `Xash_Error` + `exit(1)`, см. [`run_native_main`]).
/// На Haiku перед стартом выполняется env-подготовка `main`
/// ([`prepare_haiku_from_process`]); на прочих платформах — как `Sys_Start`.
pub fn run_native_with_args_os<I>(args_os: I) -> Result<c_int, LaunchError>
where
    I: IntoIterator<Item = std::ffi::OsString>,
{
    let args = LaunchArgs::from_os_args(args_os);
    let argv0 = args
        .strings()
        .into_iter()
        .next()
        .unwrap_or_default();
    let mut launcher = Launcher::new(NativeEngineLoader, args);
    if launcher.platform() == EnginePlatform::Haiku {
        let env = prepare_haiku_from_process(&argv0);
        launcher.apply_haiku_env(&env);
    }
    launcher.sys_start()
}

/// Точка входа нативного Linux/Unix-лаунчера (аналог `main` в xash.c:193):
/// argv из `std::env::args_os`, полный flow — в [`run_native_with_args_os`].
/// Код возврата `Host_Main` пробрасывается вызывающему (обычно — как
/// exit code процесса); ошибки загрузки ведут себя как `Xash_Error` в C:
/// печать в stderr + `exit(1)` ([`exit_with_launch_error`]).
pub fn run_native_main() -> c_int {
    match run_native_with_args_os(std::env::args_os()) {
        Ok(code) => code,
        Err(err) => exit_with_launch_error(&err),
    }
}

/// Тело `WinMain` после получения широких аргументов (xash.c:237-260):
/// конверсия `LPWSTR*` -> `char**` ([`wide_args_to_launch_args`]) ->
/// `Sys_Start`. (Освобождение `LocalFree`/`free` здесь не нужно —
/// Rust-владение; код возврата пробрасывается как есть.)
pub fn win_main_with_wide_args<L: EngineLoader>(
    loader: L,
    wide_args: &[Vec<u16>],
) -> Result<c_int, LaunchError> {
    run_with_args(loader, wide_args_to_launch_args(wide_args))
}

/// Wide-кодирование одного OS-аргумента (REALIZATION CLEANUP):
/// на Windows — точный `OsStrExt::encode_wide` (UTF-16 без потерь,
/// включая невалидные для UTF-8 последовательности), на прочих
/// платформах — lossy UTF-16 из строки. Завершающий U+0000 не входит
/// (как в `CommandLineToArgvW`-массиве он добавляется отдельно в C).
pub fn encode_wide(arg: &std::ffi::OsStr) -> Vec<u16> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        arg.encode_wide().collect()
    }
    #[cfg(not(windows))]
    {
        arg.to_string_lossy().encode_utf16().collect()
    }
}

/// Нативное получение аргументов WinMain: `CommandLineToArgvW(
/// GetCommandLineW(), ...)` (xash.c:242). REALIZATION CLEANUP: вместо
/// WinAPI-паники — настоящие аргументы текущего процесса на всех
/// платформах: `std::env::args_os()` с wide-кодированием
/// [`encode_wide`] (на Windows — точный `encode_wide`, на Linux —
/// lossy UTF-16; Linux-путь уже реален через [`run_native_main`]).
/// Переопределение нужно только для синтетической командной строки.
pub fn command_line_to_argv_wide() -> Vec<Vec<u16>> {
    std::env::args_os()
        .map(|a| encode_wide(&a))
        .collect()
}

/// Полный WinMain (xash.c:237-261): аргументы — [`command_line_to_argv_wide`]
/// (реальный `args_os`); конверсия/старт живут в
/// [`win_main_with_wide_args`].
pub fn win_main<L: EngineLoader>(loader: L) -> Result<c_int, LaunchError> {
    win_main_with_wide_args(loader, &command_line_to_argv_wide())
}

/// `GetStringLastError` (xash.c:114-125): `FormatMessageA` в буфер 1024.
/// REALIZATION CLEANUP: нейтральная пустая строка без WinAPI и без
/// паники (Win32-код последней ошибки вне Windows недоступен).
/// Размер буфера C — [`WIN_ERROR_BUFFER_SIZE`].
pub fn get_string_last_error() -> String {
    String::new()
}

// ─────────────────── in-memory лоадер (реальная логика для тестов) ───────────────────
/// Лоадер поверх ручной таблицы символов: [`EngineLoader`] реализован
/// по-настоящему (открывает все пути, кроме помеченных failing, ищет
/// символы в таблице, пишет opened/closed/query-журналы) — тестовая/
/// интеграционная замена нативного dlopen. Хэндл один (невалидный —
/// только при `failing_open`), как у одного `dlmount` в C.
#[derive(Debug)]
pub struct InMemoryEngineLoader {
    handle: usize,
    symbols: HashMap<String, usize>,
    failing_open: bool,
    error: String,
    opened: std::cell::RefCell<Vec<String>>,
    closed: std::cell::RefCell<Vec<usize>>,
    queried: std::cell::RefCell<Vec<String>>,
}

/// Хэндл in-memory модуля по умолчанию (ненулевой).
pub const IN_MEMORY_HANDLE: usize = 0x1000;

impl Default for InMemoryEngineLoader {
    fn default() -> Self {
        Self {
            handle: IN_MEMORY_HANDLE,
            symbols: HashMap::new(),
            failing_open: false,
            error: String::new(),
            opened: std::cell::RefCell::new(Vec::new()),
            closed: std::cell::RefCell::new(Vec::new()),
            queried: std::cell::RefCell::new(Vec::new()),
        }
    }
}

impl InMemoryEngineLoader {
    pub fn new() -> Self {
        Self::default()
    }

    /// Лоадер, у которого `dlopen` всегда падает с этим текстом ошибки.
    pub fn failing_open(error: &str) -> Self {
        Self {
            failing_open: true,
            error: error.to_owned(),
            ..Self::default()
        }
    }

    /// Зарегистрировать символ (адрес — обычно `fn as usize`).
    pub fn register_symbol(&mut self, name: &str, addr: usize) {
        self.symbols.insert(name.to_owned(), addr);
    }

    pub fn with_symbol(mut self, name: &str, addr: usize) -> Self {
        self.register_symbol(name, addr);
        self
    }

    /// Текст, который вернёт `dlerror` (например, для отсутствующего символа).
    pub fn set_error(&mut self, error: &str) {
        self.error = error.to_owned();
    }

    /// Все пути, которые просили открыть (включая неудачные).
    pub fn opened_paths(&self) -> Vec<String> {
        self.opened.borrow().clone()
    }

    /// Все закрытые хэндлы в порядке вызовов.
    pub fn closed_handles(&self) -> Vec<usize> {
        self.closed.borrow().clone()
    }

    /// Все запрошенные имена символов в порядке вызовов.
    pub fn queried_symbols(&self) -> Vec<String> {
        self.queried.borrow().clone()
    }
}

impl EngineLoader for InMemoryEngineLoader {
    fn dlopen(&self, path: &str) -> usize {
        self.opened.borrow_mut().push(path.to_owned());
        if self.failing_open {
            0
        } else {
            self.handle
        }
    }

    fn dlsym(&self, handle: usize, symbol: &str) -> usize {
        self.queried.borrow_mut().push(symbol.to_owned());
        if handle != self.handle {
            return 0;
        }
        self.symbols.get(symbol).copied().unwrap_or(0)
    }

    fn dlclose(&self, handle: usize) {
        if handle != 0 {
            self.closed.borrow_mut().push(handle);
        }
    }

    fn dlerror(&self) -> String {
        self.error.clone()
    }
}

// ─────────────────── тесты ───────────────────
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::ffi::{c_void, CStr};

    thread_local! {
        static MAIN_CALLS: RefCell<Vec<MainCall>> = const { RefCell::new(Vec::new()) };
        static SHUTDOWN_CALLS: RefCell<usize> = const { RefCell::new(0) };
    }

    #[derive(Debug, Clone, PartialEq)]
    struct MainCall {
        argc: c_int,
        argv: Vec<String>,
        progname: String,
        chg: qboolean,
        has_callback: bool,
        callback_is_sys_change_game: bool,
    }

    fn read_cstr(p: *const c_char) -> String {
        if p.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
        }
    }

    unsafe extern "C" fn mock_main(
        argc: c_int,
        argv: *mut *mut c_char,
        progname: *const c_char,
        chg: qboolean,
        func: Option<ChangeGameFn>,
    ) -> c_int {
        let mut argvs = Vec::new();
        for i in 0..argc {
            let p = *argv.add(i as usize);
            argvs.push(read_cstr(p));
        }
        let tramp: ChangeGameFn = sys_change_game;
        let is_sys = func.map_or(false, |f| f as *const c_void == tramp as *const c_void);
        MAIN_CALLS.with(|c| {
            c.borrow_mut().push(MainCall {
                argc,
                argv: argvs,
                progname: read_cstr(progname),
                chg,
                has_callback: func.is_some(),
                callback_is_sys_change_game: is_sys,
            })
        });
        42
    }

    unsafe extern "C" fn mock_shutdown() {
        SHUTDOWN_CALLS.with(|c| *c.borrow_mut() += 1);
    }

    fn shutdown_count() -> usize {
        SHUTDOWN_CALLS.with(|c| *c.borrow())
    }

    fn clear_records() {
        MAIN_CALLS.with(|c| c.borrow_mut().clear());
        SHUTDOWN_CALLS.with(|c| *c.borrow_mut() = 0);
    }

    fn main_calls() -> Vec<MainCall> {
        MAIN_CALLS.with(|c| c.borrow().clone())
    }

    fn addr_of(f: InitFn) -> usize {
        f as *const c_void as usize
    }

    fn addr_of_shutdown(f: ShutdownFn) -> usize {
        f as *const c_void as usize
    }

    fn loader_with_shutdown() -> InMemoryEngineLoader {
        InMemoryEngineLoader::new()
            .with_symbol(HOST_MAIN_SYMBOL, addr_of(mock_main as InitFn))
            .with_symbol(HOST_SHUTDOWN_SYMBOL, addr_of_shutdown(mock_shutdown as ShutdownFn))
    }

    fn loader_without_shutdown() -> InMemoryEngineLoader {
        InMemoryEngineLoader::new().with_symbol(HOST_MAIN_SYMBOL, addr_of(mock_main as InitFn))
    }

    fn args2() -> LaunchArgs {
        LaunchArgs::from_strings(&["xash".to_string(), "+map".to_string()]).unwrap()
    }

    #[test]
    fn lib_name_per_platform_and_dedicated() {
        assert_eq!(engine_lib_name(EnginePlatform::Apple, false), "libxash.dylib");
        assert_eq!(engine_lib_name(EnginePlatform::Apple, true), "libxash.dylib");
        assert_eq!(engine_lib_name(EnginePlatform::Unix, false), "libxash.so");
        assert_eq!(engine_lib_name(EnginePlatform::Unix, true), "libxash.so");
        assert_eq!(engine_lib_name(EnginePlatform::Haiku, false), "libxash.so");
        assert_eq!(engine_lib_name(EnginePlatform::Windows, false), "xash_sdl.dll");
        assert_eq!(engine_lib_name(EnginePlatform::Windows, true), "xash_dedicated.dll");
        assert_eq!(
            XASHLIB,
            engine_lib_name(current_engine_platform(), false)
        );
    }

    #[test]
    fn qboolean_abi_is_c_int() {
        assert_eq!(std::mem::size_of::<qboolean>(), std::mem::size_of::<c_int>());
        assert_eq!(QFALSE, 0);
        assert_eq!(QTRUE, 1);
    }

    #[test]
    fn scan_args_and_argv_pointers_with_null_sentinel() {
        let a = scan_args(&["prog".to_string(), "-game".to_string(), "valve".to_string()]).unwrap();
        assert_eq!(a.argc(), 3);
        assert_eq!(a.len(), 3);
        assert_eq!(a.strings(), vec!["prog", "-game", "valve"]);
        let ptrs = a.argv_pointers();
        assert_eq!(ptrs.len(), 4);
        assert!(ptrs[3].is_null());
        // NUL внутри строки — как в C невозможно, здесь Err.
        assert!(scan_args(&["a\0b".to_string()]).is_err());
    }

    #[test]
    fn wide_args_conversion() {
        assert_eq!(wide_arg_to_bytes(&[0x48, 0x69, 0]), b"Hi");
        assert_eq!(wide_arg_to_bytes(&[0x61, 0, 0x62]), b"a"); // стоп на NUL
        // Суррогатная пара U+1F600.
        assert_eq!(wide_arg_to_bytes(&[0xD83D, 0xDE00]), "😀".as_bytes());
        let a = wide_args_to_launch_args(&[vec![0x70, 0x72, 0x6F, 0x67, 0], vec![0x2D, 0x78, 0]]);
        assert_eq!(a.strings(), vec!["prog", "-x"]);
    }

    #[test]
    fn game_dir_validate_and_truncate() {
        assert_eq!(validate_change_game_arg(None), Err(LaunchError::NullGameDir));
        assert_eq!(validate_change_game_arg(Some("")), Err(LaunchError::NullGameDir));
        assert_eq!(
            validate_change_game_arg(Some("valve\0extra")),
            Ok("valve")
        );
        assert_eq!(truncate_game_dir(&"x".repeat(200)).len(), 127);
        assert_eq!(truncate_game_dir("valve"), "valve");
        assert_eq!(truncate_game_dir("ab\0cd"), "ab");
    }

    #[test]
    fn error_buffer_truncates_like_vsnprintf() {
        let long = "a".repeat(20_000);
        assert_eq!(format_xash_error(&long).len(), ERROR_BUFFER_SIZE - 1);
        assert_eq!(format_xash_error("Unable to load the libxash.so: oops"),
            "Unable to load the libxash.so: oops");
        // Тексты C дословно.
        assert_eq!(
            LaunchError::LoadFailed { lib: "libxash.so", source: "nope".into() }.to_string(),
            "Unable to load the libxash.so: nope"
        );
        assert_eq!(
            LaunchError::MissingHostMain { lib: "libxash.so", source: "nope".into() }.to_string(),
            "libxash.so missed 'Host_Main' export: nope"
        );
        assert_eq!(LaunchError::NullGameDir.to_string(), "Sys_ChangeGame: NULL gamedir");
        assert_eq!(
            LaunchError::MissingHostShutdown.to_string(),
            "Sys_ChangeGame: missed 'Host_Shutdown' export\n"
        );
    }

    #[test]
    fn load_engine_success_and_symbol_order() {
        clear_records();
        let loader = loader_with_shutdown();
        let eng = load_engine(&loader, "libxash.so", "libxash.so").unwrap();
        assert!(eng.has_shutdown());
        assert_eq!(loader.opened_paths(), vec!["libxash.so"]);
        assert_eq!(
            loader.queried_symbols(),
            vec![HOST_MAIN_SYMBOL, HOST_SHUTDOWN_SYMBOL]
        );
        // Shutdown необязателен: без символа — None, не ошибка.
        let loader2 = loader_without_shutdown();
        let eng2 = load_engine(&loader2, "libxash.so", "libxash.so").unwrap();
        assert!(!eng2.has_shutdown());
    }

    #[test]
    fn load_engine_failures() {
        let mut failing = InMemoryEngineLoader::failing_open("cannot open");
        failing.set_error("cannot open");
        let err = load_engine(&failing, "libxash.so", "libxash.so").unwrap_err();
        assert_eq!(err.to_string(), "Unable to load the libxash.so: cannot open");
        assert_eq!(failing.opened_paths().len(), 1);

        let mut no_main = InMemoryEngineLoader::new();
        no_main.set_error("undefined symbol");
        let err = load_engine(&no_main, "xash_sdl.dll", "xash_sdl.dll").unwrap_err();
        assert_eq!(
            err.to_string(),
            "xash_sdl.dll missed 'Host_Main' export: undefined symbol"
        );
    }

    #[test]
    fn sys_start_calls_main_with_valve_and_callback_then_unloads() {
        clear_records();
        let mut l = Launcher::with_options(
            loader_with_shutdown(),
            args2(),
            EnginePlatform::Unix,
            false,
        );
        assert_eq!(l.sys_start().unwrap(), 42);
        let calls = main_calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].argc, 2);
        assert_eq!(calls[0].argv, vec!["xash", "+map"]);
        assert_eq!(calls[0].progname, "valve"); // GAME_PATH
        assert_eq!(calls[0].chg, QFALSE);
        assert!(calls[0].has_callback); // shutdown есть -> Sys_ChangeGame
        assert!(calls[0].callback_is_sys_change_game);
        assert_eq!(shutdown_count(), 1); // unload зовёт Host_Shutdown
        assert_eq!(l.loader().closed_handles(), vec![IN_MEMORY_HANDLE]);
        assert!(!l.is_loaded());
    }

    #[test]
    fn sys_start_without_shutdown_passes_null_callback() {
        clear_records();
        let mut l = Launcher::with_options(
            loader_without_shutdown(),
            args2(),
            EnginePlatform::Unix,
            false,
        );
        assert_eq!(l.sys_start().unwrap(), 42);
        let calls = main_calls();
        assert_eq!(calls.len(), 1);
        assert!(!calls[0].has_callback); // NULL, как в xash.c:182
        assert_eq!(shutdown_count(), 0);
    }

    #[test]
    fn sys_change_game_reloads_and_calls_with_true() {
        clear_records();
        let mut l = Launcher::with_options(
            loader_with_shutdown(),
            args2(),
            EnginePlatform::Unix,
            false,
        );
        l.sys_load_engine().unwrap();
        let ret = l.sys_change_game(Some("changed_mod")).unwrap();
        assert_eq!(ret, 42);
        assert_eq!(l.game_dir(), "changed_mod");
        // Старый движок выгружен (shutdown+close), новый загружен.
        assert_eq!(shutdown_count(), 1);
        assert_eq!(l.loader().opened_paths().len(), 2);
        assert_eq!(l.loader().closed_handles(), vec![IN_MEMORY_HANDLE]);
        let calls = main_calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].progname, "changed_mod");
        assert_eq!(calls[0].chg, QTRUE);
        assert!(calls[0].callback_is_sys_change_game);
        assert!(l.is_loaded()); // после change game — без unload (как в C)
    }

    #[test]
    fn sys_change_game_error_ordering() {
        clear_records();
        // Без загруженного движка: NULL gamedir проверяется первым.
        let mut l = Launcher::with_options(
            loader_with_shutdown(),
            args2(),
            EnginePlatform::Unix,
            false,
        );
        assert_eq!(l.sys_change_game(None), Err(LaunchError::NullGameDir));
        assert_eq!(l.sys_change_game(Some("")), Err(LaunchError::NullGameDir));
        // Валидный gamedir, но нет движка/shutdown -> MissingHostShutdown.
        assert_eq!(
            l.sys_change_game(Some("valve")),
            Err(LaunchError::MissingHostShutdown)
        );
        // Движок загружен, но без Host_Shutdown — та же ошибка.
        let mut l2 = Launcher::with_options(
            loader_without_shutdown(),
            args2(),
            EnginePlatform::Unix,
            false,
        );
        l2.sys_load_engine().unwrap();
        assert_eq!(
            l2.sys_change_game(Some("valve")),
            Err(LaunchError::MissingHostShutdown)
        );
    }

    #[test]
    fn haiku_paths_and_env_defaults() {
        assert_eq!(posix_dirname("/usr/bin/xash"), "/usr/bin");
        assert_eq!(posix_dirname("xash"), ".");
        assert_eq!(posix_dirname("/xash"), "/");
        assert_eq!(posix_dirname("a/b/"), "a");
        assert_eq!(posix_dirname(""), ".");
        assert_eq!(posix_dirname("/"), "/");
        assert_eq!(
            haiku_engine_path("/mirror", "libxash.so"),
            "/mirror/libxash.so"
        );
        assert_eq!(haiku_extras_path("/base"), "/base/extras");

        let env = prepare_haiku_env("/cwd", None, None, None);
        assert_eq!(env.game, "valve");
        assert_eq!(env.basedir, "/cwd");
        assert_eq!(env.mirror_dir, "/cwd/extras");

        let env2 = prepare_haiku_env("/cwd", Some("mymod"), Some("/other"), None);
        assert_eq!(env2.game, "mymod");
        assert_eq!(env2.basedir, "/other");
        assert_eq!(env2.mirror_dir, "/other/extras"); // от эффективного basedir

        let env3 = prepare_haiku_env("/cwd", None, None, Some("/custom"));
        assert_eq!(env3.mirror_dir, "/custom");
    }

    #[test]
    fn haiku_start_uses_env_game_and_mirror_path() {
        clear_records();
        let mut l = Launcher::with_options(
            loader_with_shutdown(),
            args2(),
            EnginePlatform::Haiku,
            false,
        );
        // Без mirror — MissingMirrorDir (в C был бы UB).
        assert_eq!(l.sys_start(), Err(LaunchError::MissingMirrorDir));

        let env = prepare_haiku_env("/base", Some("haiku_mod"), None, None);
        l.apply_haiku_env(&env);
        assert_eq!(l.load_path().unwrap(), "/base/extras/libxash.so");
        assert_eq!(l.sys_start().unwrap(), 42);
        assert_eq!(l.loader().opened_paths(), vec!["/base/extras/libxash.so"]);
        let calls = main_calls();
        assert_eq!(calls[0].progname, "haiku_mod");
        assert_eq!(calls[0].chg, QFALSE);
    }

    /// PLATFORM REALIZATION smoke: настоящий dlopen/dlsym/dlclose через
    /// NativeEngineLoader на системной libm (реальная libxash не нужна):
    /// `sin` резолвится и даже считается, отсутствующая либа даёт
    /// `Err(LoadFailed)`, а libm без `Host_Main` — `Err(MissingHostMain)`.
    #[cfg(unix)]
    #[test]
    fn native_linux_dlopen_libm_dlsym_sin_and_missing_lib_err() {
        let loader = NativeEngineLoader;

        // dlopen("libm.so.6") + dlsym("sin") — реальные вызовы libc.
        let handle = loader.dlopen("libm.so.6");
        assert_ne!(handle, 0, "dlopen libm.so.6 failed");
        let sin_addr = loader.dlsym(handle, "sin");
        assert_ne!(sin_addr, 0, "dlsym sin failed");
        type SinFn = unsafe extern "C" fn(f64) -> f64;
        let sin: SinFn = unsafe { std::mem::transmute(sin_addr) };
        let v = unsafe { sin(0.5) };
        assert!((v - 0.479425538604203).abs() < 1e-12, "sin(0.5) = {}", v);
        loader.dlclose(handle);

        // Свободные формы — тот же реальный путь.
        let h2 = dlopen_native("libm.so.6");
        assert_ne!(h2, 0);
        assert_ne!(dlsym_native(h2, "cos"), 0);
        dlclose_native(h2);
        let _ = dlerror_native(); // не паникует; текст зависит от стейта dl

        // Несуществующая либа -> Err(LoadFailed) с непустым dlerror-текстом.
        let err = load_engine(
            &loader,
            "/nonexistent/w3_b081_missing_libxash.so",
            "libxash.so",
        )
        .unwrap_err();
        match err {
            LaunchError::LoadFailed { lib, source } => {
                assert_eq!(lib, "libxash.so");
                assert!(!source.is_empty(), "dlerror text must be captured");
                assert!(source.contains("w3_b081_missing_libxash"), "source: {}", source);
            }
            other => panic!("expected LoadFailed, got {:?}", other),
        }

        // Реальная либа без Host_Main -> MissingHostMain (dlsym вернул NULL).
        let err = load_engine(&loader, "libm.so.6", "libm.so.6").unwrap_err();
        assert!(
            matches!(err, LaunchError::MissingHostMain { .. }),
            "expected MissingHostMain, got {:?}",
            err
        );

        // Linux message-box репортёры: просто eprintln, без паники.
        SdlMessageBoxReporter.show_error(XASH_ERROR_TITLE, "sdl reporter smoke");
        WinMessageBoxReporter.show_error(XASH_ERROR_TITLE, "win reporter smoke");
    }

    /// REALIZATION CLEANUP: бывшие паникующие точки теперь дают
    /// нейтральные/реальные значения без паники на любой платформе.
    #[test]
    fn cleanup_neutral_bodies_do_not_panic() {
        // encode_wide: валидный Unicode -> тот же UTF-16, что encode_utf16.
        assert_eq!(
            encode_wide(std::ffi::OsStr::new("héllo😀")),
            "héllo😀".encode_utf16().collect::<Vec<u16>>()
        );
        assert!(encode_wide(std::ffi::OsStr::new("")).is_empty());
        // command_line_to_argv_wide — все args_os процесса, wide-кодом.
        let expected: Vec<Vec<u16>> = std::env::args_os().map(|a| encode_wide(&a)).collect();
        assert_eq!(command_line_to_argv_wide(), expected);
        assert!(!command_line_to_argv_wide().is_empty());
        // win_main поверх failing-лоадера — Err, а не паника.
        let err = win_main(InMemoryEngineLoader::failing_open("nope")).unwrap_err();
        assert!(matches!(err, LaunchError::LoadFailed { .. }), "got {:?}", err);
        // Нейтральные фолбэки.
        assert_eq!(get_string_last_error(), "");
        let c = CString::new("valve").unwrap();
        unsafe {
            sys_change_game(std::ptr::null());
            sys_change_game(c.as_ptr());
        }
    }

    #[test]
    fn change_game_truncates_long_dir_into_buffer() {
        clear_records();
        let mut l = Launcher::with_options(
            loader_with_shutdown(),
            args2(),
            EnginePlatform::Unix,
            false,
        );
        l.sys_load_engine().unwrap();
        let long = "d".repeat(300);
        l.sys_change_game(Some(&long)).unwrap();
        assert_eq!(l.game_dir().len(), 127);
        assert_eq!(main_calls()[0].progname.len(), 127);
    }
}
