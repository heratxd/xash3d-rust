//! Порт `xash3d/engine/common/launcher.c` (104 строки) — direct xash3d
//! launcher (`SINGLE_BINARY`).
//!
//! Весь C-файл находится под `#ifdef SINGLE_BINARY`; в Rust этот крейт и
//! есть launcher, гейт на стороне интегратора (feature/cfg).
//! Включение `SDL.h` при `XASH_SDLMAIN` в файле кода не имеет — только
//! точка входа SDL (`main` в другом месте), здесь это no-op.
//!
//! Перенесено точно (реальная логика):
//! - глобалы `szGameDir[128]`, `g_iArgc`, `g_pszArgv` — поля [`Launcher`];
//! - `main`: gamedir из env `XASH3D_GAMEDIR` (копия в буфер на 32 байта)
//!   или `"valve"`, сохранение argc/argv в глобалы, вызов
//!   `Host_Main(argc, argv, gamedir, 0, &Launcher_ChangeGame)`;
//! - `Launcher_ChangeGame`: `strncpy(szGameDir, progname, 127)`,
//!   `Host_Shutdown()`, `exit(Host_Main(..., 1, &Launcher_ChangeGame))`;
//! - Emscripten: предзагрузка библиотек `menu`/`server`/`client`
//!   (`EMSCRIPTEN_LIB_FS`) и NODEFS-mount (`XASH_DEDICATED`), в исходном
//!   порядке и до `Host_Main`;
//! - iOS: `IOS_LaunchDialog()` перед `Host_Main` (`TARGET_OS_IPHONE`);
//! - `WinMain` (`XASH_NOCONHOST`): wide-argv -> мультибайтовые строки
//!   (`wcstombs`), делегирование в `main`.
//!
//! Платформенные `#ifdef` моделируются полями [`PlatformOptions`]
//! (в C это compile-time, здесь — runtime-флаги, чтобы flow был
//! тестируем на любой платформе).
//!
//! REALIZATION (Linux/Unix, без внешних крейтов):
//! - [`LibraryLoader`] по умолчанию и [`NativeLibraryLoader`] — реальные
//!   `dlopen`/`dlsym`/`dlclose`/`dlerror` через локальный `extern`-блок
//!   (`#[link(name = "dl")]` на Linux, паттерн `native_dl` из W3-B081);
//!   `flags == 0` в `load_library` — `RTLD_NOW`, иначе flags идут в
//!   `dlopen` как есть;
//! - [`EngineHost::host_main`] по умолчанию возвращает 0 (успех),
//!   [`EngineHost::host_shutdown`] — no-op: C-вызывающие это терпят
//!   (код возврата только уходит в `exit(code)`). Настоящий движок
//!   подключается переопределением или через [`FnTableEngineHost`]/
//!   [`EngineHostFnTable`] (таблица fn-указателей); [`NoopEngineHost`] —
//!   готовый пустой хост. `ios_launch_dialog`/`emscripten_mount_nodefs`
//!   на Linux — no-op (в C ветки вырезаны `#ifdef`/`TARGET_OS_IPHONE`);
//! - [`CommandLineProvider`] по умолчанию и [`EnvCommandLineProvider`] —
//!   `std::env::args_os()` в wide-строки (на Windows — `encode_wide`).
//!   На не-Unix `dlopen`-дефолты возвращают NULL-хэндл (нужен WinAPI
//!   у интегратора).
//!
//! Отклонения (безопасный Rust):
//! - `strncpy(buf32, src, 32)` в C при длине >= 32 не ставит NUL
//!   (пере-экранирование при чтении как C-строки) — здесь обрезка до
//!   32 байт с `from_utf8_lossy`, NUL не нужен;
//! - `exit(code)` в C — [`Launcher::change_game`] возвращает code,
//!   [`Launcher::change_game_and_exit`] делает `process::exit(code)`;
//! - `WinMain` в C не возвращает значение (результат `main`
//!   выбрасывается) — здесь возвращается код `main`;
//! - callback `&Launcher_ChangeGame` (`void*` в сигнатуре C) не может
//!   захватить `&mut Launcher`/`&mut EngineHost` — модель
//!   [`LauncherCallback::ChangeGame`], движок при смене игры вызывает
//!   обратно [`Launcher::change_game`].
//!
//! Минимальные типы, помеченные `dedup` (интегратору смержить с главными):
//! [`LibraryHandle`], [`SymbolHandle`] — локальные хендлы лоадера.

#![allow(non_camel_case_types, non_snake_case)]

use std::os::raw::c_char;

// ---- константы оригинала (integrator: dedup — минимальные, локальные) ----

/// C: `char szGameDir[128]; // safe place to keep gamedir`.
pub const SZ_GAME_DIR_LEN: usize = 128;
/// C: `char gamedir_buf[32] = "";` в `main` + `strncpy(..., 32)`.
pub const GAMEDIR_BUF_LEN: usize = 32;
/// C: `getenv("XASH3D_GAMEDIR")`.
pub const GAMEDIR_ENV: &str = "XASH3D_GAMEDIR";
/// C: `gamedir = "valve";` при отсутствии env.
pub const DEFAULT_GAMEDIR: &str = "valve";
/// C (Emscripten, `EMSCRIPTEN_LIB_FS`):
/// `Com_LoadLibrary("menu", 0); Com_LoadLibrary("server", 0); Com_LoadLibrary("client", 0);`
pub const EM_PRELOAD_LIBS: [&str; 3] = ["menu", "server", "client"];

// ---- минимальные типы лоадера (integrator: dedup) ----

/// Minimal library handle (dedup). C: `void*` результат `Com_LoadLibrary`.
/// `raw == 0` — NULL/не загружена.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryHandle {
    /// dedup: имя/путь библиотеки, как передан в `Com_LoadLibrary`.
    pub name: String,
    /// dedup: сырой хендл dlopen/HMODULE (0 = NULL).
    pub raw: usize,
}

impl LibraryHandle {
    /// C: результат `NULL`.
    pub fn is_null(&self) -> bool {
        self.raw == 0
    }
}

/// Minimal symbol handle (dedup). Результат локального `load_symbol`
/// (dlsym/GetProcAddress у интегратора).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SymbolHandle {
    /// dedup: имя символа.
    pub name: String,
    /// dedup: адрес символа (0 = NULL).
    pub address: usize,
}

/// Реальные `dl*` из libc (glibc >= 2.34 держит их в самом libc;
/// `#[link(name = "dl")]` на Linux всё равно резолвится). Паттерн —
/// `native_dl` из W3-B081, здесь самодостаточный extern-блок.
#[cfg(unix)]
mod native_dl {
    use std::ffi::{c_int, c_void, CStr, CString};

    /// `RTLD_NOW` (Linux/macOS/BSD — 2). `RTLD_LOCAL` = 0 — по умолчанию.
    pub const RTLD_NOW: c_int = 2;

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

    /// `dlopen(path, flags)`; `flags == 0` -> `RTLD_NOW`, иначе как есть.
    /// Хэндл как `usize` (0 = NULL при неудаче/внутреннем NUL в пути).
    pub fn dlopen(path: &str, flags: i32) -> usize {
        let cpath = match CString::new(path) {
            Ok(p) => p,
            Err(_) => return 0,
        };
        let opt = if flags == 0 { RTLD_NOW } else { flags };
        let handle = unsafe { ffi::dlopen(cpath.as_ptr(), opt) };
        handle as usize
    }

    /// `dlsym(handle, symbol)`; адрес как `usize` (0 = NULL/нет символа).
    /// Pending-ошибку сбрасываем заранее, чтобы [`dlerror`] отличал
    /// «символ не найден» от стейла предыдущего лукапа.
    pub fn dlsym(handle: usize, symbol: &str) -> usize {
        if handle == 0 {
            return 0;
        }
        let csym = match CString::new(symbol) {
            Ok(s) => s,
            Err(_) => return 0,
        };
        unsafe {
            let _ = ffi::dlerror();
            ffi::dlsym(handle as *mut c_void, csym.as_ptr()) as usize
        }
    }

    /// `dlclose(handle)`; 0-хэндл игнорируется.
    pub fn dlclose(handle: usize) {
        if handle != 0 {
            unsafe {
                let _ = ffi::dlclose(handle as *mut c_void);
            }
        }
    }

    /// Текст последней ошибки загрузчика; пустая строка, если её нет.
    pub fn dlerror() -> String {
        let ptr = unsafe { ffi::dlerror() };
        if ptr.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned()
        }
    }
}

/// Локальный лоадер библиотек вместо `libloading`/dlopen (ZERO deps).
/// Сигнатуры:
/// - `load_library(path, flags) -> LibraryHandle` — C `Com_LoadLibrary(char*, int) -> void*`;
/// - `load_symbol(lib, symbol) -> SymbolHandle` — dlsym-аналог;
/// - `unload_library(lib)` — `dlclose` (добавлено, дефолт — реальный на Unix).
/// Дефолты на Unix — настоящие `dlopen`/`dlsym`/`dlclose` (см. `native_dl`);
/// на не-Unix возвращают NULL-хэндл/адрес 0 (WinAPI `LoadLibraryA` и т.п.
/// — у интегратора).
pub trait LibraryLoader {
    fn load_library(&mut self, path: &str, flags: i32) -> LibraryHandle {
        #[cfg(unix)]
        {
            let raw = native_dl::dlopen(path, flags);
            LibraryHandle {
                name: path.to_string(),
                raw,
            }
        }
        #[cfg(not(unix))]
        {
            let _ = flags;
            LibraryHandle {
                name: path.to_string(),
                raw: 0,
            }
        }
    }
    fn load_symbol(&mut self, lib: &LibraryHandle, symbol: &str) -> SymbolHandle {
        #[cfg(unix)]
        {
            SymbolHandle {
                name: symbol.to_string(),
                address: native_dl::dlsym(lib.raw, symbol),
            }
        }
        #[cfg(not(unix))]
        {
            let _ = lib;
            SymbolHandle {
                name: symbol.to_string(),
                address: 0,
            }
        }
    }
    /// C: пары `dlopen` в движке нет (библиотеки живут до конца процесса);
    /// метод нужен симметрично FFI (`dlclose`) интегратору на выгрузке.
    fn unload_library(&mut self, lib: &LibraryHandle) {
        #[cfg(unix)]
        {
            native_dl::dlclose(lib.raw);
        }
        #[cfg(not(unix))]
        {
            let _ = lib;
        }
    }
}

/// Конкретный нативный лоадер: на Unix — `dlopen(RTLD_NOW)`/`dlsym`/
/// `dlclose`/`dlerror` из libc (см. `native_dl`); на не-Unix — дефолты
/// трейта (NULL-хэндл/no-op).
#[derive(Debug, Default, Clone, Copy)]
pub struct NativeLibraryLoader;

#[cfg(unix)]
impl LibraryLoader for NativeLibraryLoader {
    fn load_library(&mut self, path: &str, flags: i32) -> LibraryHandle {
        LibraryHandle {
            name: path.to_string(),
            raw: native_dl::dlopen(path, flags),
        }
    }
    fn load_symbol(&mut self, lib: &LibraryHandle, symbol: &str) -> SymbolHandle {
        SymbolHandle {
            name: symbol.to_string(),
            address: native_dl::dlsym(lib.raw, symbol),
        }
    }
    fn unload_library(&mut self, lib: &LibraryHandle) {
        native_dl::dlclose(lib.raw);
        let _ = native_dl::dlerror();
    }
}

#[cfg(not(unix))]
impl LibraryLoader for NativeLibraryLoader {}

/// Прежнее имя стаб-лоадера (совместимость API): пустой `impl`, на Unix
/// дефолты трейта теперь реальные `dlopen`/`dlsym`/`dlclose`, на не-Unix —
/// NULL-хэндл/no-op.
#[derive(Debug)]
pub struct TodoLibraryLoader;

impl LibraryLoader for TodoLibraryLoader {}

// ---- callback движка (integrator: dedup — модель C `void* callback`) ----

/// C: `Host_Main(..., void *callback)`, всегда передаётся
/// `&Launcher_ChangeGame`. Движок вызывает его при смене игры;
/// в Rust — обратно в [`Launcher::change_game`] (нужен `&mut` доступ).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LauncherCallback {
    /// C: `&Launcher_ChangeGame`.
    ChangeGame,
}

/// C-сигнатура callback'а как есть (для справки/FFI у интегратора):
/// `void Launcher_ChangeGame(const char *progname);` — в C не возвращает
/// управление (`exit()`), в Rust — [`Launcher::change_game_and_exit`].
pub type ChangeGameCallbackFn = unsafe extern "C" fn(*const c_char);

// ---- движок (integrator: dedup — локальный трейт) ----

/// Внешние функции движка, объявленные в начале `launcher.c`:
/// `Host_Shutdown`, `Com_LoadLibrary`, `Host_Main`, плюс платформенные
/// `IOS_LaunchDialog` и Emscripten NODEFS-mount.
///
/// REALIZATION: дефолты — шов для линковки настоящего движка.
/// `host_shutdown` — no-op, `host_main` — `0` (успех): вызывающие в C
/// только отдают код в `exit(code)` / возвращают из `main`. Настоящий
/// движок переопределяет методы или даёт fn-указатели в
/// [`EngineHostFnTable`] ([`FnTableEngineHost`]); пустой хост —
/// [`NoopEngineHost`]. `com_load_library` на Unix — реальный `dlopen`
/// через [`NativeLibraryLoader`] (на не-Unix — NULL-хэндл).
pub trait EngineHost {
    /// C: `void Host_Shutdown(void);` Дефолт на Linux — no-op.
    fn host_shutdown(&mut self) {}

    /// C: `int Host_Main(int szArgc, char **szArgv, const char *szGameDir, int chg, void *callback);`
    /// `chg=0` — первичный запуск из `main`, `chg=1` — перезапуск из
    /// `Launcher_ChangeGame`. Возвращает exit-код процесса.
    /// Дефолт — `0` (успех, движок не подключён).
    fn host_main(
        &mut self,
        _argc: i32,
        _argv: &[String],
        _gamedir: &str,
        _chg: i32,
        _callback: LauncherCallback,
    ) -> i32 {
        0
    }

    /// C: `void *Com_LoadLibrary(char *, int);`
    /// На Unix по умолчанию — `dlopen` через [`NativeLibraryLoader`]
    /// (`flags == 0` -> `RTLD_NOW`); на не-Unix — NULL-хэндл (`raw == 0`).
    fn com_load_library(&mut self, name: &str, flags: i32) -> LibraryHandle {
        #[cfg(unix)]
        {
            NativeLibraryLoader.load_library(name, flags)
        }
        #[cfg(not(unix))]
        {
            let _ = flags;
            LibraryHandle {
                name: name.to_string(),
                raw: 0,
            }
        }
    }

    /// C: `void IOS_LaunchDialog(void);` (`TARGET_OS_IPHONE`).
    /// Дефолт — no-op на любой платформе, включая iOS (реальный диалог
    /// переопределяет интегратор).
    fn ios_launch_dialog(&mut self) {
        #[cfg(target_os = "ios")]
        {
            // Дефолт no-op и на iOS: реальный диалог — у интегратора.
        }
        #[cfg(not(target_os = "ios"))]
        {
        }
    }

    /// C (Emscripten + `XASH_DEDICATED`): JS
    /// `FS.mkdir('/xash'); FS.mount(NODEFS, {root:'.'}, '/xash'); FS.chdir('/xash');`
    /// в `try{...}catch(e){}` — исключения глотаются. Реализация у
    /// интегратора не должна паниковать наружу (эквивалент catch).
    /// Дефолт — no-op на любой платформе, включая Emscripten (реальный
    /// mount переопределяет интегратор).
    fn emscripten_mount_nodefs(&mut self) {
        #[cfg(target_os = "emscripten")]
        {
            // Дефолт no-op и на Emscripten (аналог пустого catch в C):
            // реальный NODEFS-mount — у интегратора.
        }
        #[cfg(not(target_os = "emscripten"))]
        {
        }
    }
}

/// Прежнее имя стаб-хоста (совместимость API): пустой `impl` поверх
/// дефолтов трейта — на Linux `host_main` возвращает 0, `host_shutdown`
/// no-op, `com_load_library` — реальный `dlopen`. Настоящий движок
/// подключается переопределением методов, не этим типом.
#[derive(Debug)]
pub struct TodoEngineHost;

impl EngineHost for TodoEngineHost {}

/// Готовый пустой хост: движок не подключён, все дефолты трейта
/// (Linux: успех 0 / no-op / `dlopen`).
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopEngineHost;

impl EngineHost for NoopEngineHost {}

/// C: `void Host_Shutdown(void);` как fn-указатель таблицы шва.
pub type HostShutdownFn = fn();
/// C: `int Host_Main(int, char**, const char*, int, void*);` в Rust-виде
/// (argv — срез строк, callback — [`LauncherCallback`]).
pub type HostMainFn =
    fn(i32, &[String], &str, i32, LauncherCallback) -> i32;
/// C: `void* Com_LoadLibrary(char*, int);` в Rust-виде.
pub type ComLoadLibraryFn = fn(&str, i32) -> LibraryHandle;

/// Таблица fn-указателей настоящего движка для [`FnTableEngineHost`].
/// `None`-поле = дефолт трейта: `host_main` -> 0, `host_shutdown` ->
/// no-op, `com_load_library` -> `dlopen` на Unix.
#[derive(Debug, Clone, Copy, Default)]
pub struct EngineHostFnTable {
    /// C: `Host_Main`.
    pub host_main: Option<HostMainFn>,
    /// C: `Host_Shutdown`.
    pub host_shutdown: Option<HostShutdownFn>,
    /// C: `Com_LoadLibrary` (None — [`NativeLibraryLoader`]).
    pub com_load_library: Option<ComLoadLibraryFn>,
}

impl EngineHostFnTable {
    /// Пустая таблица: все вызовы уйдут в дефолты (успех/no-op/dlopen).
    pub const fn empty() -> Self {
        EngineHostFnTable {
            host_main: None,
            host_shutdown: None,
            com_load_library: None,
        }
    }

    /// Таблица только с двумя обязательными функциями движка.
    pub const fn new(host_main: HostMainFn, host_shutdown: HostShutdownFn) -> Self {
        EngineHostFnTable {
            host_main: Some(host_main),
            host_shutdown: Some(host_shutdown),
            com_load_library: None,
        }
    }
}

/// Конкретный [`EngineHost`] поверх [`EngineHostFnTable`]: заданный
/// fn-указатель вызывается как есть, `None` — дефолт трейта
/// (Linux: `host_main` -> 0, `host_shutdown` no-op, загрузка — `dlopen`).
#[derive(Debug, Clone, Copy)]
pub struct FnTableEngineHost {
    /// Шов к настоящему движку (`Host_Main`/`Host_Shutdown`/`Com_LoadLibrary`).
    pub table: EngineHostFnTable,
    /// Лоадер для `com_load_library` при `table.com_load_library == None`.
    pub loader: NativeLibraryLoader,
}

impl Default for FnTableEngineHost {
    fn default() -> Self {
        FnTableEngineHost {
            table: EngineHostFnTable::empty(),
            loader: NativeLibraryLoader,
        }
    }
}

impl FnTableEngineHost {
    /// Хост поверх заданной таблицы (лоадер — нативный).
    pub const fn new(table: EngineHostFnTable) -> Self {
        FnTableEngineHost {
            table,
            loader: NativeLibraryLoader,
        }
    }

    /// Пустой хост: `host_main` -> 0, `host_shutdown` no-op,
    /// `com_load_library` — `dlopen` на Unix.
    pub const fn empty() -> Self {
        Self::new(EngineHostFnTable::empty())
    }
}

impl EngineHost for FnTableEngineHost {
    fn host_shutdown(&mut self) {
        match self.table.host_shutdown {
            Some(f) => f(),
            None => {}
        }
    }

    fn host_main(
        &mut self,
        argc: i32,
        argv: &[String],
        gamedir: &str,
        chg: i32,
        callback: LauncherCallback,
    ) -> i32 {
        match self.table.host_main {
            Some(f) => f(argc, argv, gamedir, chg, callback),
            None => 0,
        }
    }

    fn com_load_library(&mut self, name: &str, flags: i32) -> LibraryHandle {
        match self.table.com_load_library {
            Some(f) => f(name, flags),
            None => self.loader.load_library(name, flags),
        }
    }
}

/// Платформенные `#ifdef` из `launcher.c` как runtime-флаги (integrator: dedup).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlatformOptions {
    /// C: `#ifdef __EMSCRIPTEN__` (+ `EMSCRIPTEN_LIB_FS` для предзагрузки).
    pub emscripten_lib_fs: bool,
    /// C: `#ifdef __EMSCRIPTEN__` + `#ifdef XASH_DEDICATED` (NODEFS-mount).
    pub emscripten_dedicated: bool,
    /// C: `#if TARGET_OS_IPHONE` (`IOS_LaunchDialog` перед `Host_Main`).
    pub target_os_iphone: bool,
}

impl PlatformOptions {
    /// Обычная десктопная платформа: все платформенные ветки выключены.
    pub const fn native() -> Self {
        PlatformOptions {
            emscripten_lib_fs: false,
            emscripten_dedicated: false,
            target_os_iphone: false,
        }
    }
}

// ---- Win32 (XASH_NOCONHOST, integrator: dedup — локальный трейт) ----

/// C (`WinMain`): `CommandLineToArgvW(GetCommandLineW(), &szArgc)` -> `LPWSTR*`.
/// REALIZATION: по умолчанию — `std::env::args_os()` настоящего процесса
/// (на Linux/Unix — lossy UTF-16 из `args_os`, на Windows — точный
/// `encode_wide`); переопределение нужно только для синтетической
/// командной строки из одного `GetCommandLineW`.
pub trait CommandLineProvider {
    /// Возвращает wide-аргументы (без завершающего NULL — C его добавляет
    /// в `calloc(szArgc + 1)`, в Rust это длина `Vec`).
    fn command_line_to_argv_w(&mut self) -> Vec<Vec<u16>> {
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            std::env::args_os()
                .map(|a| a.as_os_str().encode_wide().collect())
                .collect()
        }
        #[cfg(not(windows))]
        {
            std::env::args_os()
                .map(|a| a.to_string_lossy().encode_utf16().collect())
                .collect()
        }
    }
}

/// Конкретный провайдер из настоящего процесса (`std::env::args_os`).
#[derive(Debug, Default, Clone, Copy)]
pub struct EnvCommandLineProvider;

impl CommandLineProvider for EnvCommandLineProvider {}

/// Прежнее имя стаб-провайдера (совместимость API): пустой `impl`,
/// на Linux дефолт трейта — реальный `args_os` (не стаб).
#[derive(Debug)]
pub struct TodoCommandLineProvider;

impl CommandLineProvider for TodoCommandLineProvider {}

// ---- чистая логика (REAL) ----

/// C: `strncpy(dst, src, n)` для байтового буфера: копирует до `n` байт
/// источника, остаток dst — нулями (как padding в `strncpy`).
/// Возвращает число скопированных байт. Здесь вызывается с
/// `n = dst.len() - 1` для `szGameDir` (C: `sizeof(szGameDir) - 1`),
/// поэтому последний байт буфера всегда NUL.
pub fn strncpy_into(dst: &mut [u8], src: &str, n: usize) -> usize {
    let take = n.min(dst.len()).min(src.len());
    dst[..take].copy_from_slice(&src.as_bytes()[..take]);
    for b in &mut dst[take..] {
        *b = 0;
    }
    take
}

/// C в `main`:
/// ```c
/// const char *gamedir = getenv("XASH3D_GAMEDIR");
/// if (!gamedir) gamedir = "valve";
/// else { strncpy(gamedir_buf, gamedir, 32); gamedir = gamedir_buf; }
/// ```
/// `None` -> [`DEFAULT_GAMEDIR`]; `Some(v)` -> обрезка до
/// [`GAMEDIR_BUF_LEN`] байт (пустая строка остаётся пустой, как в C).
pub fn resolve_gamedir(env_value: Option<&str>) -> String {
    match env_value {
        None => DEFAULT_GAMEDIR.to_string(),
        Some(v) => {
            let bytes = v.as_bytes();
            let take = bytes.len().min(GAMEDIR_BUF_LEN);
            String::from_utf8_lossy(&bytes[..take]).into_owned()
        }
    }
}

/// Чтение env как в C `getenv(GAMEDIR_ENV)` + [`resolve_gamedir`].
/// Не-UTF8 значение теряется в lossy-конверсии (в C остались бы байты).
pub fn gamedir_from_env() -> String {
    let v = std::env::var_os(GAMEDIR_ENV).map(|s| s.to_string_lossy().into_owned());
    resolve_gamedir(v.as_deref())
}

/// C (`WinMain`): `wcstombs`-конверсия каждого wide-аргумента
/// (`malloc(wcslen(arg)+1)`). Эквивалент без ANSI-codepage:
/// `String::from_utf16_lossy` (потеря кодовой страницы — см. NEEDS).
pub fn wide_argv_to_mbcs(wide: &[Vec<u16>]) -> Vec<String> {
    wide.iter().map(|a| String::from_utf16_lossy(a)).collect()
}

// ---- Launcher: глобалы + flow (REAL) ----

/// Глобалы `launcher.c` как структура (в C — file-scope переменные):
/// `szGameDir[128]`, `g_iArgc`, `g_pszArgv`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launcher {
    /// C: `char szGameDir[128]; // safe place to keep gamedir`.
    pub szGameDir: [u8; SZ_GAME_DIR_LEN],
    /// C: `int g_iArgc;`
    pub g_iArgc: i32,
    /// C: `char **g_pszArgv;` — в Rust владеющий `Vec<String>`.
    pub g_pszArgv: Vec<String>,
}

impl Default for Launcher {
    fn default() -> Self {
        Launcher {
            szGameDir: [0; SZ_GAME_DIR_LEN],
            g_iArgc: 0,
            g_pszArgv: Vec::new(),
        }
    }
}

impl Launcher {
    pub fn new() -> Self {
        Self::default()
    }

    /// C: чтение `szGameDir` как C-строки (до первого NUL).
    pub fn sz_game_dir_str(&self) -> String {
        let end = self
            .szGameDir
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(self.szGameDir.len());
        String::from_utf8_lossy(&self.szGameDir[..end]).into_owned()
    }

    /// C: `g_iArgc = argc; g_pszArgv = argv;`
    pub fn store_args(&mut self, argv: &[String]) {
        self.g_iArgc = argv.len() as i32;
        self.g_pszArgv = argv.to_vec();
    }

    /// C: `Launcher_ChangeGame` без завершающего `exit()` (его делает
    /// [`Launcher::change_game_and_exit`]; в C `exit(Host_Main(...))`
    /// просто возвращает код из процесса):
    /// ```c
    /// strncpy(szGameDir, progname, sizeof(szGameDir) - 1);
    /// Host_Shutdown();
    /// exit(Host_Main(g_iArgc, g_pszArgv, szGameDir, 1, &Launcher_ChangeGame));
    /// ```
    pub fn change_game<H: EngineHost>(&mut self, host: &mut H, progname: &str) -> i32 {
        strncpy_into(&mut self.szGameDir, progname, SZ_GAME_DIR_LEN - 1);
        let gamedir = self.sz_game_dir_str();
        host.host_shutdown();
        host.host_main(
            self.g_iArgc,
            &self.g_pszArgv,
            &gamedir,
            1,
            LauncherCallback::ChangeGame,
        )
    }

    /// C: `exit(Host_Main(...))` из `Launcher_ChangeGame` — никогда не
    /// возвращает управление.
    pub fn change_game_and_exit<H: EngineHost>(&mut self, host: &mut H, progname: &str) -> ! {
        let code = self.change_game(host, progname);
        std::process::exit(code)
    }

    /// C: тело `main` (без сигнатуры и без Emscripten-обёрток вне файла):
    /// gamedir из env-значения -> Emscripten-предзагрузка -> NODEFS-mount
    /// -> сохранить argc/argv -> iOS-диалог -> `Host_Main(..., 0, ...)`.
    /// Порядок вызовов повторяет C построчно.
    pub fn run_main<H: EngineHost>(
        &mut self,
        host: &mut H,
        argv: &[String],
        env_gamedir: Option<&str>,
        platform: PlatformOptions,
    ) -> i32 {
        let gamedir = resolve_gamedir(env_gamedir);

        if platform.emscripten_lib_fs {
            for lib in EM_PRELOAD_LIBS {
                let _ = host.com_load_library(lib, 0);
            }
        }
        if platform.emscripten_dedicated {
            host.emscripten_mount_nodefs();
        }

        self.store_args(argv);

        if platform.target_os_iphone {
            host.ios_launch_dialog();
        }

        host.host_main(
            self.g_iArgc,
            &self.g_pszArgv,
            &gamedir,
            0,
            LauncherCallback::ChangeGame,
        )
    }

    /// Как [`Launcher::run_main`], но gamedir читается из настоящего env
    /// (`getenv("XASH3D_GAMEDIR")`, [`gamedir_from_env`]).
    pub fn run_main_from_env<H: EngineHost>(
        &mut self,
        host: &mut H,
        argv: &[String],
        platform: PlatformOptions,
    ) -> i32 {
        let env_value = std::env::var_os(GAMEDIR_ENV).map(|s| s.to_string_lossy().into_owned());
        self.run_main(host, argv, env_value.as_deref(), platform)
    }
}

/// C: свободная функция `main(argc, argv)` — обёртка над
/// [`Launcher::run_main`] для интегратора.
pub fn launcher_main<H: EngineHost>(
    launcher: &mut Launcher,
    host: &mut H,
    argv: &[String],
    env_gamedir: Option<&str>,
    platform: PlatformOptions,
) -> i32 {
    launcher.run_main(host, argv, env_gamedir, platform)
}

/// C: `void Launcher_ChangeGame(const char *progname);` — обёртка над
/// [`Launcher::change_game`] (возвращает код; `exit` — в
/// [`Launcher::change_game_and_exit`]).
pub fn launcher_change_game<H: EngineHost>(
    launcher: &mut Launcher,
    host: &mut H,
    progname: &str,
) -> i32 {
    launcher.change_game(host, progname)
}

/// C: `WinMain` (`XASH_NOCONHOST`): wide-argv -> `wcstombs` в
/// `char**` -> `main(szArgc, szArgv)`. В C результат `main` не
/// возвращается из `WinMain` — здесь возвращается (см. doc крейта).
pub fn win_main<H: EngineHost, P: CommandLineProvider>(
    launcher: &mut Launcher,
    host: &mut H,
    provider: &mut P,
    env_gamedir: Option<&str>,
    platform: PlatformOptions,
) -> i32 {
    let wide = provider.command_line_to_argv_w();
    let argv = wide_argv_to_mbcs(&wide);
    launcher.run_main(host, &argv, env_gamedir, platform)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockHost {
        calls: Vec<String>,
        main_code: i32,
        last_argc: i32,
        last_argv: Vec<String>,
        last_gamedir: String,
        last_chg: i32,
        last_callback: Option<LauncherCallback>,
    }

    impl MockHost {
        fn new(main_code: i32) -> Self {
            MockHost {
                main_code,
                ..Default::default()
            }
        }
    }

    impl EngineHost for MockHost {
        fn host_shutdown(&mut self) {
            self.calls.push("shutdown".to_string());
        }
        fn host_main(
            &mut self,
            argc: i32,
            argv: &[String],
            gamedir: &str,
            chg: i32,
            callback: LauncherCallback,
        ) -> i32 {
            self.calls.push(format!("host_main(chg={chg})"));
            self.last_argc = argc;
            self.last_argv = argv.to_vec();
            self.last_gamedir = gamedir.to_string();
            self.last_chg = chg;
            self.last_callback = Some(callback);
            self.main_code
        }
        fn com_load_library(&mut self, name: &str, flags: i32) -> LibraryHandle {
            self.calls.push(format!("load({name},{flags})"));
            LibraryHandle {
                name: name.to_string(),
                raw: 0,
            }
        }
        fn ios_launch_dialog(&mut self) {
            self.calls.push("ios_dialog".to_string());
        }
        fn emscripten_mount_nodefs(&mut self) {
            self.calls.push("nodefs_mount".to_string());
        }
    }

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn resolve_gamedir_default_and_env() {
        assert_eq!(resolve_gamedir(None), "valve");
        assert_eq!(resolve_gamedir(Some("cstrike")), "cstrike");
        // getenv вернул "" (не NULL) — C сохраняет пустую строку.
        assert_eq!(resolve_gamedir(Some("")), "");
    }

    #[test]
    fn resolve_gamedir_truncates_to_32_bytes() {
        let long = "a".repeat(40);
        let out = resolve_gamedir(Some(&long));
        assert_eq!(out.len(), 32);
        assert_eq!(out, "a".repeat(32));
    }

    #[test]
    fn main_flow_native_stores_args_and_calls_host_main_chg0() {
        let mut l = Launcher::new();
        let mut h = MockHost::new(7);
        let argv = args(&["xash3d", "-game", "valve"]);
        let code = l.run_main(&mut h, &argv, None, PlatformOptions::native());
        assert_eq!(code, 7);
        assert_eq!(h.calls, ["host_main(chg=0)"]);
        assert_eq!(h.last_gamedir, "valve");
        assert_eq!(h.last_chg, 0);
        assert_eq!(h.last_callback, Some(LauncherCallback::ChangeGame));
        assert_eq!(l.g_iArgc, 3);
        assert_eq!(l.g_pszArgv, argv);
        assert_eq!(h.last_argc, 3);
        assert_eq!(h.last_argv, argv);
    }

    #[test]
    fn main_flow_env_gamedir_passed_through() {
        let mut l = Launcher::new();
        let mut h = MockHost::new(0);
        let _ = l.run_main(
            &mut h,
            &args(&["xash3d"]),
            Some("cstrike"),
            PlatformOptions::native(),
        );
        assert_eq!(h.last_gamedir, "cstrike");
    }

    #[test]
    fn main_flow_emscripten_preload_order_before_host_main() {
        let mut l = Launcher::new();
        let mut h = MockHost::new(0);
        let opts = PlatformOptions {
            emscripten_lib_fs: true,
            emscripten_dedicated: true,
            target_os_iphone: false,
        };
        let _ = l.run_main(&mut h, &args(&["xash3d"]), None, opts);
        assert_eq!(
            h.calls,
            [
                "load(menu,0)",
                "load(server,0)",
                "load(client,0)",
                "nodefs_mount",
                "host_main(chg=0)"
            ]
        );
    }

    #[test]
    fn main_flow_ios_dialog_before_host_main() {
        let mut l = Launcher::new();
        let mut h = MockHost::new(0);
        let opts = PlatformOptions {
            target_os_iphone: true,
            ..PlatformOptions::native()
        };
        let _ = l.run_main(&mut h, &args(&["xash3d"]), None, opts);
        assert_eq!(h.calls, ["ios_dialog", "host_main(chg=0)"]);
    }

    #[test]
    fn change_game_strncpy_shutdown_then_host_main_chg1() {
        let mut l = Launcher::new();
        l.store_args(&args(&["xash3d", "-game", "valve"]));
        let mut h = MockHost::new(3);
        let code = l.change_game(&mut h, "cstrike");
        assert_eq!(code, 3);
        assert_eq!(h.calls, ["shutdown", "host_main(chg=1)"]);
        assert_eq!(h.last_gamedir, "cstrike");
        assert_eq!(h.last_chg, 1);
        assert_eq!(h.last_callback, Some(LauncherCallback::ChangeGame));
        assert_eq!(l.sz_game_dir_str(), "cstrike");
        assert_eq!(h.last_argv, args(&["xash3d", "-game", "valve"]));
        assert_eq!(h.last_argc, 3);
    }

    #[test]
    fn change_game_strncpy_truncates_to_127_and_nul_pads() {
        let mut l = Launcher::new();
        let mut h = MockHost::new(0);
        let long = "b".repeat(200);
        let _ = l.change_game(&mut h, &long);
        assert_eq!(l.szGameDir[127], 0);
        assert_eq!(l.sz_game_dir_str().len(), 127);
        assert_eq!(h.last_gamedir.len(), 127);
    }

    #[test]
    fn change_game_short_name_zero_padded() {
        let mut buf = [0xFFu8; SZ_GAME_DIR_LEN];
        let copied = strncpy_into(&mut buf, "ab", SZ_GAME_DIR_LEN - 1);
        assert_eq!(copied, 2);
        assert_eq!(&buf[..2], b"ab");
        assert!(buf[2..].iter().all(|&b| b == 0));
    }

    #[test]
    fn wide_argv_conversion() {
        let wide: Vec<Vec<u16>> = vec![
            "xash3d".encode_utf16().collect(),
            Vec::new(),
            "valve".encode_utf16().collect(),
        ];
        assert_eq!(wide_argv_to_mbcs(&wide), args(&["xash3d", "", "valve"]));
        assert!(wide_argv_to_mbcs(&[]).is_empty());
    }

    struct MockProvider;
    impl CommandLineProvider for MockProvider {
        fn command_line_to_argv_w(&mut self) -> Vec<Vec<u16>> {
            vec![
                "xash3d.exe".encode_utf16().collect(),
                "-game".encode_utf16().collect(),
                "cstrike".encode_utf16().collect(),
            ]
        }
    }

    #[test]
    fn win_main_converts_and_delegates_to_main() {
        let mut l = Launcher::new();
        let mut h = MockHost::new(5);
        let mut p = MockProvider;
        let code = win_main(
            &mut l,
            &mut h,
            &mut p,
            None,
            PlatformOptions::native(),
        );
        assert_eq!(code, 5);
        assert_eq!(l.g_pszArgv, args(&["xash3d.exe", "-game", "cstrike"]));
        assert_eq!(h.last_gamedir, "valve");
        assert_eq!(h.last_chg, 0);
    }

    // На не-Unix dlopen-дефолты платформенно-гейтнуты в NULL-хэндл/no-op
    // без паники; на Unix тот же тип — реальный dlopen (см.
    // native_loader_* ниже), тест гейтится cfg.
    #[cfg(not(unix))]
    #[test]
    fn non_unix_loader_returns_null_handles() {
        let mut loader = TodoLibraryLoader;
        let lib = loader.load_library("menu", 0);
        assert!(lib.is_null());
        assert_eq!(lib.name, "menu");
        let sym = loader.load_symbol(&lib, "sin");
        assert_eq!(sym.address, 0);
        assert_eq!(sym.name, "sin");
        loader.unload_library(&lib);

        let mut host = TodoEngineHost;
        let lib2 = host.com_load_library("menu", 0);
        assert!(lib2.is_null());
        assert_eq!(lib2.name, "menu");
        host.ios_launch_dialog();
        host.emscripten_mount_nodefs();
    }

    #[test]
    fn default_engine_host_is_noop_success() {
        // Дефолты трейта: host_main -> 0, host_shutdown/ios/emscripten
        // не паникуют (на Linux веток C нет). Todo/Noop/FnTable-empty —
        // все три пустых хоста ведут себя одинаково.
        let mut h = TodoEngineHost;
        assert_eq!(
            h.host_main(0, &[], "valve", 0, LauncherCallback::ChangeGame),
            0
        );
        h.host_shutdown();
        h.ios_launch_dialog();
        h.emscripten_mount_nodefs();

        let mut n = NoopEngineHost::default();
        assert_eq!(
            n.host_main(2, &args(&["xash3d"]), "valve", 1, LauncherCallback::ChangeGame),
            0
        );
        n.host_shutdown();

        let mut f = FnTableEngineHost::empty();
        assert_eq!(
            f.host_main(0, &[], "valve", 0, LauncherCallback::ChangeGame),
            0
        );
        f.host_shutdown();
    }

    #[cfg(unix)]
    #[test]
    fn native_loader_dlopen_libm_dlsym_sin_and_missing() {
        // Реальные dlopen("libm.so.6") + dlsym("sin") + dlclose.
        let mut loader = NativeLibraryLoader;
        let lib = loader.load_library("libm.so.6", 0);
        assert!(!lib.is_null(), "dlopen libm.so.6 failed");
        assert_eq!(lib.name, "libm.so.6");

        let sym = loader.load_symbol(&lib, "sin");
        assert_ne!(sym.address, 0, "dlsym sin failed");
        assert_eq!(sym.name, "sin");

        let missing = loader.load_symbol(&lib, "w2_b049_no_such_symbol_xyz");
        assert_eq!(missing.address, 0);

        loader.unload_library(&lib);

        // Несуществующая библиотека — NULL-хэндл, не паника.
        let bad = loader.load_library("w2_b049_no_such_lib_xyz.so", 0);
        assert!(bad.is_null());

        // Пустой Todo*-лоадер на Unix — те же реальные дефолты трейта.
        let mut todo = TodoLibraryLoader;
        let lib2 = todo.load_library("libm.so.6", 0);
        assert!(!lib2.is_null());
        todo.unload_library(&lib2);
    }

    #[cfg(unix)]
    #[test]
    fn fn_table_host_delegates_and_falls_back_to_dlopen() {
        use std::sync::atomic::{AtomicI32, Ordering};
        static SHUTDOWN_CALLS: AtomicI32 = AtomicI32::new(0);
        static MAIN_CHG: AtomicI32 = AtomicI32::new(-1);

        fn fake_shutdown() {
            SHUTDOWN_CALLS.fetch_add(1, Ordering::SeqCst);
        }
        fn fake_main(
            _argc: i32,
            _argv: &[String],
            gamedir: &str,
            chg: i32,
            _callback: LauncherCallback,
        ) -> i32 {
            MAIN_CHG.store(chg, Ordering::SeqCst);
            if gamedir == "cstrike" {
                42
            } else {
                1
            }
        }
        fn fake_load(name: &str, _flags: i32) -> LibraryHandle {
            LibraryHandle {
                name: name.to_string(),
                raw: 12345,
            }
        }

        SHUTDOWN_CALLS.store(0, Ordering::SeqCst);
        let table = EngineHostFnTable {
            host_main: Some(fake_main),
            host_shutdown: Some(fake_shutdown),
            com_load_library: Some(fake_load),
        };
        let mut h = FnTableEngineHost::new(table);
        let code = h.host_main(1, &args(&["xash3d"]), "cstrike", 1, LauncherCallback::ChangeGame);
        assert_eq!(code, 42);
        assert_eq!(MAIN_CHG.load(Ordering::SeqCst), 1);
        h.host_shutdown();
        assert_eq!(SHUTDOWN_CALLS.load(Ordering::SeqCst), 1);
        let lib = h.com_load_library("anything", 0);
        assert_eq!(lib.raw, 12345);
        assert_eq!(lib.name, "anything");

        // Пустой com_load_library в таблице -> реальный dlopen лоадера.
        let mut e = FnTableEngineHost::empty();
        let lib2 = e.com_load_library("libm.so.6", 0);
        assert!(!lib2.is_null());
        NativeLibraryLoader.unload_library(&lib2);
    }

    #[cfg(unix)]
    #[test]
    fn env_command_line_provider_matches_args_os() {
        let expected: Vec<Vec<u16>> = std::env::args_os()
            .map(|a| a.to_string_lossy().encode_utf16().collect())
            .collect();
        let mut p = EnvCommandLineProvider;
        assert_eq!(p.command_line_to_argv_w(), expected);
        // Прежний Todo*-провайдер на Linux — тот же реальный args_os.
        let mut t = TodoCommandLineProvider;
        assert_eq!(t.command_line_to_argv_w(), expected);
    }
}
