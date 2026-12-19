//! Порт `xash3d/loader/loader.c` (62 строки) + `loader.h` (36 строк) —
//! тонкие Wine-обёртки Win32 loader'а MPlayer/Xash3D: преобразование
//! `__cdecl` -> `__stdcall` для DLL-вызовов (`LoadLibraryA` и т.д.) с
//! printf-логом.
//!
//! # Граница порта
//! - РЕАЛЬНО: все 6 функций из `loader.c` — с точными printf-строками
//!   (включая опечатку `Loader_GetProcAdderss` в оригинале), ветвлением
//!   [`Loader_GetFuncName`] (NULL `wm` -> NULL без вызова поиска) и
//!   безусловным вызовом+печатью в [`Loader_GetFuncName_int`].
//! - OS/Wine-вызовы (`LoadLibraryA`, `GetProcAddress`, `FreeLibrary`,
//!   `MODULE32_LookupHMODULE`, `PE_FindFunctionName` и profile/resource-
//!   функции из заголовка) вынесены в локальный трейт
//!   [`WineLoaderBackend`]; дефолты трейта — WinAPI-семантика ошибки
//!   (NULL / FALSE / 0), без паник.
//! - REALIZATION (Linux): конкретный [`LinuxWineLoaderBackend`] ходит в
//!   настоящий libc — `dlopen`/`dlsym`/`dlclose` (паттерн `native_dl` из
//!   W3-B081), имя экспорта резолвит `dladdr` (вместо PE-таблицы экспортов
//!   из pe_image.c, которой в этом батче нет), профиль читает/пишет
//!   настоящий INI-файл. `LoadStringA` остаётся швом: нужны PE-ресурсы
//!   из resource.c (другой батч), возвращается 0.
//! - `loader.h` содержит только *декларации* `GetPrivateProfileIntA_`,
//!   `GetPrivateProfileStringA_`, `WritePrivateProfileStringA_` и
//!   `LoadStringA` (+ `extern modref_list *local_wm`); их определения
//!   живут в `win32.c` / `resource.c` (другие батчи). Здесь — сигнатуры
//!   за тем же трейтом, свободные функции-обёртки только делегируют.
//!   `#include "wine/windef.h"`, `driver.h`, `mmreg.h`, `vfw.h`,
//!   `msacm.h`, `module.h` в порт не тащатся (dedup-типы ниже).
//! - `dbg_printf` (см. соседний батч `debug.h`) в C активен только под
//!   `DEBUG`; здесь он смоделирован `cfg!(debug_assertions)` локальным
//!   макросом, `printf`-вызовы (`LoadLibrary`/`FreeLibrary`/
//!   `GetFuncName_int`) печатают всегда, как в оригинале.
//!
//! Локальные минимальные типы помечены `dedup` — при слиянии заменить
//! каноническими из общих modules (см. NEEDS в SUMMARY.md).

#![allow(dead_code)]

use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr};
use std::fs;
use std::ptr;

// --- dedup: минимальные Win32/Wine-типы (windef.h / module.h) ---------------

/// integrator: dedup with windef.h — C `INT`.
pub type INT = i32;
/// integrator: dedup with windef.h — C `UINT`.
pub type UINT = u32;
/// integrator: dedup with windef.h — C `HINSTANCE` (непрозрачный handle).
pub type HINSTANCE = *mut c_void;
/// integrator: dedup with windef.h — C `HMODULE` (непрозрачный handle).
pub type HMODULE = *mut c_void;
/// integrator: dedup with windef.h — C `LPSTR` (`char *`).
pub type LPSTR = *mut c_char;
/// integrator: dedup with windef.h — C `LPCSTR` (`const char *`).
pub type LPCSTR = *const c_char;

/// integrator: dedup with wine/module.h (`WINE_MODREF`) — минимальное
/// подмножество, нужное loader.c: в C поля выступают только как
/// непрозрачный токен, передаваемый в `PE_FindFunctionName`; поле
/// `module` — реальное поле структуры (в C перед ним `next`/`prev`/
/// `type`/`binfmt`).
#[repr(C)]
#[derive(Debug)]
pub struct WineModRef {
    /// `wm->module` (HMODULE загруженного модуля).
    pub module: HMODULE,
}

impl WineModRef {
    /// Создать минимальный modref с данным `module` (для тестов/интегратора).
    pub const fn new(module: HMODULE) -> Self {
        Self { module }
    }
}

/// integrator: dedup with wine/module.h (`modref_list`, поля wm/next/prev
/// в том же порядке, что в C).
#[repr(C)]
#[derive(Debug)]
pub struct ModRefList {
    /// `wm` — модуль этого узла списка.
    pub wm: *mut WineModRef,
    /// `next` — следующий узел (NULL в хвосте).
    pub next: *mut ModRefList,
    /// `prev` — предыдущий узел (NULL в голове).
    pub prev: *mut ModRefList,
}

/// `extern modref_list *local_wm;` из loader.h (определение — в module.c,
/// другой батч; здесь только объявление глобали, инициализация NULL).
#[allow(non_upper_case_globals)]
pub static mut local_wm: *mut ModRefList = ptr::null_mut();

// --- dbg_printf: локальный аналог debug.h -----------------------------------

/// `dbg_printf(...)`: в debug-сборке `printf`, иначе no-op (аргументы
/// выбрасываются, как в C при неопределённом DEBUG).
#[cfg(debug_assertions)]
macro_rules! dbg_printf {
    ($($t:tt)*) => {
        print!($($t)*)
    };
}
#[cfg(not(debug_assertions))]
macro_rules! dbg_printf {
    ($($t:tt)*) => {{}};
}

/// Строка для `%s` в C: NULL-указатель glibc-`printf` печатает как
/// `(null)`; валидный указатель — содержимое C-строки (lossy UTF-8).
fn cstr_or_null(s: *const c_char) -> String {
    if s.is_null() {
        "(null)".to_string()
    } else {
        // SAFETY: вызывающий гарантирует валидную NUL-терминированную
        // строку (в C — результат PE_FindFunctionName / таблица экспортов).
        unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned()
    }
}

// --- OS/Wine-бэкенд (шов + Linux-реализация) --------------------------------

/// Копирование строки в WinAPI-буфер `dest` на `len` байт (как
/// `GetPrivateProfileStringA`/`LoadStringA` при отсутствии значения):
/// максимум `len-1` символов + NUL, возврат — число скопированных
/// символов без NUL. NULL-`dest`/`len==0` -> 0, буфер не тронут.
fn copy_to_dest(src: &[u8], dest: LPSTR, len: UINT) -> INT {
    if dest.is_null() || len == 0 {
        return 0;
    }
    let n = (src.len()).min((len - 1) as usize);
    // SAFETY: вызывающий гарантирует буфер на len байт.
    unsafe {
        ptr::copy_nonoverlapping(src.as_ptr(), dest as *mut u8, n);
        *dest.add(n) = 0;
    }
    n.min(INT::MAX as usize) as INT
}

/// OS/Wine-вызовы, нужные loader.c/h. Дефолты — НЕ паники, а WinAPI-
/// семантика ошибки: NULL-указатель / FALSE / 0 (для profile-int —
/// `default_value`, как при отсутствующем ключе; для profile-string —
/// копия `def_val`). Реальную работу даёт [`LinuxWineLoaderBackend`];
/// тесты переопределяют нужные методы фейком.
///
/// Возврат [`free_library`](WineLoaderBackend::free_library) —
/// `BOOL` WinAPI; в C результат игнорируется, обёртка его отбрасывает.
pub trait WineLoaderBackend {
    /// `LoadLibraryA(name)`; NULL = неудача загрузки.
    fn load_library_a(&mut self, name: &CStr) -> *mut c_void {
        let _ = name;
        ptr::null_mut()
    }
    /// `GetProcAddress((HMODULE)hndl, name)`; NULL = не найден.
    fn get_proc_address(&mut self, hndl: *mut c_void, name: &CStr) -> *mut c_void {
        let _ = (hndl, name);
        ptr::null_mut()
    }
    /// `FreeLibrary((HMODULE)hndl)`; FALSE = неудача/неизвестный модуль.
    fn free_library(&mut self, hndl: *mut c_void) -> bool {
        let _ = hndl;
        false
    }
    /// `MODULE32_LookupHMODULE((HMODULE)h)` (wine/module.c); NULL = нет модуля.
    fn lookup_hmodule(&mut self, h: *mut c_void) -> *mut WineModRef {
        let _ = h;
        ptr::null_mut()
    }
    /// `PE_FindFunctionName(wm, func)` (wine/pe_image.h); NULL = не разрешилась.
    fn pe_find_function_name(&mut self, wm: *mut WineModRef, func: *mut c_void) -> *const c_char {
        let _ = (wm, func);
        ptr::null()
    }
    /// `GetPrivateProfileIntA_(appname, keyname, default, filename)`.
    /// Дефолт шва: `default_value` (WinAPI при отсутствующем ключе).
    fn get_private_profile_int_a(
        &mut self,
        appname: &CStr,
        keyname: &CStr,
        default_value: INT,
        filename: &CStr,
    ) -> UINT {
        let _ = (appname, keyname, filename);
        default_value as UINT
    }
    /// `GetPrivateProfileStringA_(appname, keyname, def_val, dest, len, filename)`.
    /// Дефолт шва: копия `def_val` в dest (WinAPI при отсутствующем ключе).
    fn get_private_profile_string_a(
        &mut self,
        appname: &CStr,
        keyname: &CStr,
        def_val: &CStr,
        dest: LPSTR,
        len: UINT,
        filename: &CStr,
    ) -> INT {
        let _ = (appname, keyname, filename);
        copy_to_dest(def_val.to_bytes(), dest, len)
    }
    /// `WritePrivateProfileStringA_(appname, keyname, string, filename)`.
    /// Дефолт шва: 0 (неудача, как WinAPI BOOL при ошибке).
    fn write_private_profile_string_a(
        &mut self,
        appname: &CStr,
        keyname: &CStr,
        string: &CStr,
        filename: &CStr,
    ) -> INT {
        let _ = (appname, keyname, string, filename);
        0
    }
    /// `LoadStringA(instance, resource_id, buffer, buflen)` (определение
    /// в resource.c; `WINAPI`-stdcall здесь не моделируется).
    /// Дефолт шва: 0, буфер не тронут (WinAPI: строка не найдена).
    fn load_string_a(
        &mut self,
        instance: HINSTANCE,
        resource_id: UINT,
        buffer: LPSTR,
        buflen: INT,
    ) -> INT {
        let _ = (instance, resource_id, buffer, buflen);
        0
    }
}

// --- native_dl: настоящий libc-загрузчик (паттерн W3-B081) -------------------

#[cfg(unix)]
mod native_dl {
    use std::ffi::{c_char, c_int, c_void, CStr};

    /// `RTLD_NOW` (Linux/macOS/BSD — 2) | `RTLD_LOCAL` (0) — как
    /// `dlopen(x, RTLD_NOW)` в xash.c.
    pub const RTLD_NOW: c_int = 2;
    /// glibc `RTLD_DI_LINKMAP` для [`ffi::dlinfo`].
    #[cfg(target_os = "linux")]
    const RTLD_DI_LINKMAP: c_int = 2;

    mod ffi {
        use std::ffi::{c_char, c_int, c_void};
        use super::DlInfo;

        #[cfg_attr(target_os = "linux", link(name = "dl"))]
        extern "C" {
            pub fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
            pub fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
            pub fn dlclose(handle: *mut c_void) -> c_int;
            pub fn dlerror() -> *mut c_char;
            pub fn dladdr(addr: *const c_void, info: *mut DlInfo) -> c_int;
            #[cfg(target_os = "linux")]
            pub fn dlinfo(handle: *mut c_void, request: c_int, arg: *mut c_void) -> c_int;
        }
    }

    /// `Dl_info` из <dlfcn.h>: поля fname/fbase/sname/saddr.
    #[repr(C)]
    pub struct DlInfo {
        pub dli_fname: *mut c_char,
        pub dli_fbase: *mut c_void,
        pub dli_sname: *mut c_char,
        pub dli_saddr: *mut c_void,
    }

    /// glibc `struct link_map` (только `l_addr` нужен для базы модуля).
    #[cfg(target_os = "linux")]
    #[repr(C)]
    pub struct LinkMap {
        pub l_addr: usize,
        pub l_name: *mut c_char,
        pub l_ld: *mut c_void,
        pub l_next: *mut LinkMap,
        pub l_prev: *mut LinkMap,
    }

    pub fn dlopen(name: &CStr) -> *mut c_void {
        unsafe {
            let _ = ffi::dlerror(); // сброс pending-ошибки
            ffi::dlopen(name.as_ptr(), RTLD_NOW)
        }
    }

    pub fn dlsym(handle: *mut c_void, name: &CStr) -> *mut c_void {
        unsafe {
            let _ = ffi::dlerror();
            ffi::dlsym(handle, name.as_ptr())
        }
    }

    pub fn dlclose(handle: *mut c_void) -> bool {
        !handle.is_null() && unsafe { ffi::dlclose(handle) } == 0
    }

    /// Текст последней ошибки загрузчика (копия); NULL/пусто -> "".
    pub fn dlerror() -> String {
        let p = unsafe { ffi::dlerror() };
        if p.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
        }
    }

    /// `dladdr(addr)` -> (sname, fbase, saddr) или None, если адрес не
    /// принадлежит ни одному загруженному объекту / имени нет.
    pub fn dladdr_name(addr: *const c_void) -> Option<(*const c_char, *mut c_void, *mut c_void)> {
        let mut info = DlInfo {
            dli_fname: std::ptr::null_mut(),
            dli_fbase: std::ptr::null_mut(),
            dli_sname: std::ptr::null_mut(),
            dli_saddr: std::ptr::null_mut(),
        };
        let rc = unsafe { ffi::dladdr(addr, &mut info) };
        if rc == 0 || info.dli_sname.is_null() {
            None
        } else {
            Some((info.dli_sname as *const c_char, info.dli_fbase, info.dli_saddr))
        }
    }

    /// База (load address) модуля по dlopen-хэндлу через
    /// `dlinfo(RTLD_DI_LINKMAP)`; только Linux/glibc, иначе None.
    /// SAFETY-контракт вызывающего: хэндл настоящий (из dlopen).
    #[cfg(target_os = "linux")]
    pub fn module_base(handle: *mut c_void) -> Option<usize> {
        let mut lm: *mut LinkMap = std::ptr::null_mut();
        let rc = unsafe {
            ffi::dlinfo(
                handle,
                RTLD_DI_LINKMAP,
                &mut lm as *mut *mut LinkMap as *mut c_void,
            )
        };
        if rc == 0 && !lm.is_null() {
            Some(unsafe { (*lm).l_addr })
        } else {
            None
        }
    }
}

// --- INI: настоящий Get/WritePrivateProfile* поверх файла -------------------
// Семантика WinAPI для .ini (секции [app], key=value, сравнение без
// регистра). Отличие от loader/win32.c: там Wine-хак через реестр
// (Software\IniFileMapping, нужен registry.c другого батча) — здесь
// прямой разбор файла, что и обещает имя PrivateProfile в WinAPI.

fn ini_value(path: &str, app: &str, key: &str) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    let mut in_section = false;
    for line in content.lines() {
        let t = line.trim();
        if t.starts_with(';') {
            continue;
        }
        if let Some(rest) = t.strip_prefix('[') {
            if let Some(end) = rest.find(']') {
                in_section = rest[..end].trim().eq_ignore_ascii_case(app);
                continue;
            }
        }
        if in_section {
            if let Some(eq) = t.find('=') {
                if t[..eq].trim().eq_ignore_ascii_case(key) {
                    return Some(t[eq + 1..].trim().to_string());
                }
            }
        }
    }
    None
}

/// `atoi` как в оригинале win32.c: пробелы, знак, префикс цифр;
/// нет цифр -> 0.
fn ini_atoi(s: &str) -> INT {
    let t = s.trim_start();
    let (neg, digits) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let mut v: i64 = 0;
    let mut any = false;
    for ch in digits.chars() {
        match ch.to_digit(10) {
            Some(d) => {
                any = true;
                v = (v * 10 + d as i64).min(2_147_483_648);
            }
            None => break,
        }
    }
    if !any {
        return 0;
    }
    let v = if neg { -v } else { v };
    v.clamp(INT::MIN as i64, INT::MAX as i64) as INT
}

/// Записать/обновить `key=value` в секции `[app]`: существующая строка
/// заменяется на месте, отсутствующий ключ вставляется в конец секции,
/// отсутствующая секция дописывается в конец файла. Родительская
/// папка должна существовать. false при любой ошибке ввода/имён.
fn ini_write(path: &str, app: &str, key: &str, value: &str) -> bool {
    if app.is_empty()
        || key.is_empty()
        || app.contains(['[', ']', '\n', '\r'])
        || key.contains(['=', '\n', '\r'])
        || value.contains(['\n', '\r'])
    {
        return false;
    }
    let existing = fs::read_to_string(path).unwrap_or_default();
    let mut lines: Vec<String> = existing.lines().map(str::to_string).collect();
    let mut sec_start: Option<usize> = None;
    let mut sec_end = lines.len();
    let mut key_idx: Option<usize> = None;
    for i in 0..lines.len() {
        let t = lines[i].trim().to_string();
        if let Some(rest) = t.strip_prefix('[') {
            if let Some(end) = rest.find(']') {
                if sec_start.is_some() {
                    sec_end = i;
                    break;
                }
                if rest[..end].trim().eq_ignore_ascii_case(app) {
                    sec_start = Some(i);
                }
                continue;
            }
        }
        if sec_start.is_some() && key_idx.is_none() && !t.starts_with(';') {
            if let Some(eq) = t.find('=') {
                if t[..eq].trim().eq_ignore_ascii_case(key) {
                    key_idx = Some(i);
                }
            }
        }
    }
    let newline = format!("{key}={value}");
    match key_idx {
        Some(i) => lines[i] = newline,
        None => match sec_start {
            Some(_) => lines.insert(sec_end, newline),
            None => {
                lines.push(format!("[{app}]"));
                lines.push(newline);
            }
        },
    }
    let mut out = lines.join("\n");
    out.push('\n');
    fs::write(path, out).is_ok()
}

// --- LinuxWineLoaderBackend: конкретный бэкенд -------------------------------

/// Конкретный Linux-бэкенд [`WineLoaderBackend`].
///
/// - `LoadLibraryA`/`GetProcAddress`/`FreeLibrary` — настоящий
///   `dlopen(RTLD_NOW)`/`dlsym`/`dlclose` (см. `native_dl`); имя либы
///   передаётся как есть (soname/путь ELF, напр. `libm.so.6`).
///   NULL-хэндл в `GetProcAddress` = `RTLD_DEFAULT` (глобальный поиск).
/// - Реестр модулей как `local_wm`-список в Wine: `module` у modref —
///   dlopen-хэндл; параллельно ведётся вторичный ключ по базе загрузки
///   (`dlinfo` -> `l_addr`, Linux), чтобы lookup принимал и Wine-вариант
///   HMODULE=база. Незарегистрированные указатели никогда не
///   разыменовываются: lookup/free по ним честно возвращают NULL/FALSE.
/// - `PE_FindFunctionName` — `dladdr`: имя только при точном совпадении
///   `dli_saddr == func` (как точный поиск по экспортам в PE) и, для
///   зарегистрированных модулей, при совпадении базы с `dli_fbase`.
///   Возвращаемый указатель указывает в dynstr загруженной либы —
///   жив, пока модуль загружен. Нюанс ELF: для IFUNC-символов glibc
///   `dli_sname` может называть реализацию, а не алиас (sin -> sinf64...).
/// - Profile — настоящий INI-файл (см. `ini_*` выше).
/// - `LoadStringA` — шов: PE-ресурсы живут в resource.c (другой батч),
///   возвращается 0, буфер не тронут.
pub struct LinuxWineLoaderBackend {
    /// dlopen-хэндл (как usize) -> modref (Box: адрес стабилен).
    modules: HashMap<usize, Box<WineModRef>>,
    /// база загрузки -> dlopen-хэндл (вторичный ключ lookup, только Linux).
    by_base: HashMap<usize, usize>,
    /// Текст ошибки последнего неудачного `dlopen` (`dlerror`).
    last_error: String,
}

impl LinuxWineLoaderBackend {
    pub fn new() -> Self {
        Self {
            modules: HashMap::new(),
            by_base: HashMap::new(),
            last_error: String::new(),
        }
    }

    /// Ошибка последнего неудачного [`load_library_a`](WineLoaderBackend::load_library_a)
    /// (текст `dlerror`); пустая строка, если ошибок не было.
    pub fn last_error(&self) -> &str {
        &self.last_error
    }

    /// Зарегистрировать только что открытую либу (хэндл настоящий).
    fn register(&mut self, handle: *mut c_void) {
        let key = handle as usize;
        self.modules
            .entry(key)
            .or_insert_with(|| Box::new(WineModRef::new(handle)));
        #[cfg(all(unix, target_os = "linux"))]
        if let Some(base) = native_dl::module_base(handle) {
            if base != 0 {
                self.by_base.insert(base, key);
            }
        }
    }

    /// Разрешить хэндл или базу загрузки в dlopen-хэндл по реестру.
    /// Произвольные указатели не разыменовываются (ключи — целые числа).
    fn resolve_handle(&self, h: *mut c_void) -> Option<*mut c_void> {
        if h.is_null() {
            return None;
        }
        let key = h as usize;
        if self.modules.contains_key(&key) {
            Some(h)
        } else {
            self.by_base.get(&key).map(|&handle| handle as *mut c_void)
        }
    }
}

impl Default for LinuxWineLoaderBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl WineLoaderBackend for LinuxWineLoaderBackend {
    fn load_library_a(&mut self, name: &CStr) -> *mut c_void {
        #[cfg(unix)]
        {
            let h = native_dl::dlopen(name);
            if h.is_null() {
                self.last_error = native_dl::dlerror();
                return ptr::null_mut();
            }
            self.last_error.clear();
            self.register(h);
            h
        }
        #[cfg(not(unix))]
        {
            let _ = name;
            self.last_error = "dlopen: unsupported platform (need Unix/glibc)".to_string();
            ptr::null_mut()
        }
    }

    fn get_proc_address(&mut self, hndl: *mut c_void, name: &CStr) -> *mut c_void {
        #[cfg(unix)]
        {
            // NULL = RTLD_DEFAULT: dlsym(NULL, ...) ищет глобально.
            let handle = if hndl.is_null() {
                ptr::null_mut()
            } else {
                match self.resolve_handle(hndl) {
                    Some(h) => h,
                    None => return ptr::null_mut(),
                }
            };
            native_dl::dlsym(handle, name)
        }
        #[cfg(not(unix))]
        {
            let _ = (hndl, name);
            ptr::null_mut()
        }
    }

    fn free_library(&mut self, hndl: *mut c_void) -> bool {
        #[cfg(unix)]
        {
            let handle = match self.resolve_handle(hndl) {
                Some(h) => h,
                None => return false,
            };
            let ok = native_dl::dlclose(handle);
            let key = handle as usize;
            self.modules.remove(&key);
            self.by_base.retain(|_, v| *v != key);
            ok
        }
        #[cfg(not(unix))]
        {
            let _ = hndl;
            false
        }
    }

    fn lookup_hmodule(&mut self, h: *mut c_void) -> *mut WineModRef {
        // Реестр — аналог списка local_wm: только загруженные нами
        // модули, поиск по хэндлу или (Linux) по базе загрузки.
        let handle = match self.resolve_handle(h) {
            Some(h) => h,
            None => return ptr::null_mut(),
        };
        match self.modules.get_mut(&(handle as usize)) {
            Some(wm) => &mut **wm as *mut WineModRef,
            None => ptr::null_mut(),
        }
    }

    fn pe_find_function_name(&mut self, wm: *mut WineModRef, func: *mut c_void) -> *const c_char {
        #[cfg(unix)]
        {
            if wm.is_null() || func.is_null() {
                return ptr::null();
            }
            // SAFETY: wm — живой modref вызывающего (контракт C).
            let module = unsafe { (*wm).module };
            let (sname, fbase, saddr) = match native_dl::dladdr_name(func) {
                Some(x) => x,
                None => return ptr::null(),
            };
            // PE-версия требует точного адреса экспорта.
            if saddr != func {
                return ptr::null();
            }
            #[cfg(target_os = "linux")]
            {
                // Для зарегистрированного модуля сверяем базу: экспорт
                // обязан принадлежать именно ему. Незарегистрированный
                // wm не разыменовываем через dlinfo (может быть подделкой).
                if !module.is_null()
                    && self.modules.contains_key(&(module as usize))
                {
                    if let Some(base) = native_dl::module_base(module) {
                        if base != fbase as usize {
                            return ptr::null();
                        }
                    }
                }
            }
            sname
        }
        #[cfg(not(unix))]
        {
            let _ = (wm, func);
            ptr::null()
        }
    }

    fn get_private_profile_int_a(
        &mut self,
        appname: &CStr,
        keyname: &CStr,
        default_value: INT,
        filename: &CStr,
    ) -> UINT {
        let app = appname.to_string_lossy();
        let key = keyname.to_string_lossy();
        let file = filename.to_string_lossy();
        match ini_value(&file, &app, &key) {
            Some(v) => ini_atoi(&v) as UINT,
            None => default_value as UINT,
        }
    }

    fn get_private_profile_string_a(
        &mut self,
        appname: &CStr,
        keyname: &CStr,
        def_val: &CStr,
        dest: LPSTR,
        len: UINT,
        filename: &CStr,
    ) -> INT {
        if dest.is_null() || len == 0 {
            return 0;
        }
        let app = appname.to_string_lossy();
        let key = keyname.to_string_lossy();
        let file = filename.to_string_lossy();
        match ini_value(&file, &app, &key) {
            Some(v) => copy_to_dest(v.as_bytes(), dest, len),
            None => copy_to_dest(def_val.to_bytes(), dest, len),
        }
    }

    fn write_private_profile_string_a(
        &mut self,
        appname: &CStr,
        keyname: &CStr,
        string: &CStr,
        filename: &CStr,
    ) -> INT {
        let ok = ini_write(
            &filename.to_string_lossy(),
            &appname.to_string_lossy(),
            &keyname.to_string_lossy(),
            &string.to_string_lossy(),
        );
        if ok { 1 } else { 0 }
    }

    /// Шов: нужны PE-ресурсы (resource.c, другой батч) — 0, буфер цел.
    fn load_string_a(
        &mut self,
        instance: HINSTANCE,
        resource_id: UINT,
        buffer: LPSTR,
        buflen: INT,
    ) -> INT {
        let _ = (instance, resource_id, buffer, buflen);
        0
    }
}

// --- loader.c: обёртки (реальная логика) -------------------------------------

/// `Loader_LoadLibrary(name)`: `printf(...)` + `LoadLibraryA(name)`.
#[allow(non_snake_case)]
pub fn Loader_LoadLibrary<B: WineLoaderBackend + ?Sized>(
    backend: &mut B,
    name: &CStr,
) -> *mut c_void {
    println!("Loader_LoadLibrary( \"{}\" )", name.to_string_lossy());
    backend.load_library_a(name)
}

/// `Loader_GetProcAddress(hndl, name)`: `dbg_printf(...)` +
/// `GetProcAddress((HMODULE)hndl, name)`. Опечатка `GetProcAdderss`
/// в лог-строке оригинала сохранена дословно.
#[allow(non_snake_case)]
pub fn Loader_GetProcAddress<B: WineLoaderBackend + ?Sized>(
    backend: &mut B,
    hndl: *mut c_void,
    name: &CStr,
) -> *mut c_void {
    dbg_printf!(
        "Loader_GetProcAdderss( {:?}, \"{}\" )\n",
        hndl,
        name.to_string_lossy()
    );
    backend.get_proc_address(hndl, name)
}

/// `Loader_FreeLibrary(hndl)`: `printf(...)` + `FreeLibrary((HMODULE)hndl)`
/// (возврат BOOL в C игнорируется).
#[allow(non_snake_case)]
pub fn Loader_FreeLibrary<B: WineLoaderBackend + ?Sized>(backend: &mut B, hndl: *mut c_void) {
    println!("Loader_FreeLibrary( {:?} )", hndl);
    backend.free_library(hndl);
}

/// `Loader_GetDllHandle(hndl)`: `dbg_printf(...)` +
/// `(void*)MODULE32_LookupHMODULE((HMODULE)hndl)`.
#[allow(non_snake_case)]
pub fn Loader_GetDllHandle<B: WineLoaderBackend + ?Sized>(
    backend: &mut B,
    hndl: *mut c_void,
) -> *mut WineModRef {
    dbg_printf!("Loader_GetDllHandle( {:?} )\n", hndl);
    backend.lookup_hmodule(hndl)
}

/// `Loader_GetFuncName(hndl, func)`: lookup modref по handle; найден —
/// `PE_FindFunctionName(wm, func)`, не найден (NULL) — NULL без поиска.
#[allow(non_snake_case)]
pub fn Loader_GetFuncName<B: WineLoaderBackend + ?Sized>(
    backend: &mut B,
    hndl: *mut c_void,
    func: *mut c_void,
) -> *const c_char {
    let wm = backend.lookup_hmodule(hndl);
    if !wm.is_null() {
        backend.pe_find_function_name(wm, func)
    } else {
        ptr::null()
    }
}

/// `Loader_GetFuncName_int(wm, func)`: БЕЗ lookup и без проверки на NULL —
/// всегда `PE_FindFunctionName(wm, func)`, затем `printf` результата
/// (`%p` печатает именно `func`, как в C) и возврат результата.
#[allow(non_snake_case)]
pub fn Loader_GetFuncName_int<B: WineLoaderBackend + ?Sized>(
    backend: &mut B,
    wm: *mut WineModRef,
    func: *mut c_void,
) -> *const c_char {
    let s = backend.pe_find_function_name(wm, func);
    println!(
        "Loader_GetFuncName_int( {:?} ) => \"{}\"",
        func,
        cstr_or_null(s)
    );
    s
}

// --- loader.h: декларации-обёртки (определения в win32.c/resource.c) --------

/// `GetPrivateProfileIntA_(appname, keyname, default_value, filename)` —
/// только делегирование в трейт (реализация — win32.c, другой батч).
#[allow(non_snake_case)]
pub fn GetPrivateProfileIntA_<B: WineLoaderBackend + ?Sized>(
    backend: &mut B,
    appname: &CStr,
    keyname: &CStr,
    default_value: INT,
    filename: &CStr,
) -> UINT {
    backend.get_private_profile_int_a(appname, keyname, default_value, filename)
}

/// `GetPrivateProfileStringA_(appname, keyname, def_val, dest, len, filename)`.
#[allow(non_snake_case)]
pub fn GetPrivateProfileStringA_<B: WineLoaderBackend + ?Sized>(
    backend: &mut B,
    appname: &CStr,
    keyname: &CStr,
    def_val: &CStr,
    dest: LPSTR,
    len: UINT,
    filename: &CStr,
) -> INT {
    backend.get_private_profile_string_a(appname, keyname, def_val, dest, len, filename)
}

/// `WritePrivateProfileStringA_(appname, keyname, string, filename)`.
#[allow(non_snake_case)]
pub fn WritePrivateProfileStringA_<B: WineLoaderBackend + ?Sized>(
    backend: &mut B,
    appname: &CStr,
    keyname: &CStr,
    string: &CStr,
    filename: &CStr,
) -> INT {
    backend.write_private_profile_string_a(appname, keyname, string, filename)
}

/// `LoadStringA(instance, resource_id, buffer, buflen)` — из loader.h
/// (реализация — resource.c, другой батч).
#[allow(non_snake_case)]
pub fn LoadStringA<B: WineLoaderBackend + ?Sized>(
    backend: &mut B,
    instance: HINSTANCE,
    resource_id: UINT,
    buffer: LPSTR,
    buflen: INT,
) -> INT {
    backend.load_string_a(instance, resource_id, buffer, buflen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    fn ptr(v: usize) -> *mut c_void {
        v as *mut c_void
    }

    /// Фейковый бэкенд: счётчики вызовов + запоминание аргументов,
    /// возвращает заданные значения. Каждый тест перекрывает нужные
    /// ему методы; остальные дали бы дефолты шва (NULL/0).
    #[derive(Default)]
    struct Fake {
        load_ret: *mut c_void,
        proc_ret: *mut c_void,
        lookup_ret: *mut WineModRef,
        find_ret: *const c_char,
        profile_int_ret: UINT,
        profile_str_ret: INT,
        write_ret: INT,
        load_string_ret: INT,
        load_calls: usize,
        proc_calls: usize,
        free_calls: usize,
        lookup_calls: usize,
        find_calls: usize,
        profile_calls: usize,
        last_name: String,
        last_find_wm: *mut WineModRef,
        last_default: INT,
    }

    impl WineLoaderBackend for Fake {
        fn load_library_a(&mut self, name: &CStr) -> *mut c_void {
            self.load_calls += 1;
            self.last_name = name.to_string_lossy().into_owned();
            self.load_ret
        }
        fn get_proc_address(&mut self, hndl: *mut c_void, name: &CStr) -> *mut c_void {
            let _ = hndl;
            self.proc_calls += 1;
            self.last_name = name.to_string_lossy().into_owned();
            self.proc_ret
        }
        fn free_library(&mut self, hndl: *mut c_void) -> bool {
            let _ = hndl;
            self.free_calls += 1;
            true
        }
        fn lookup_hmodule(&mut self, h: *mut c_void) -> *mut WineModRef {
            let _ = h;
            self.lookup_calls += 1;
            self.lookup_ret
        }
        fn pe_find_function_name(
            &mut self,
            wm: *mut WineModRef,
            func: *mut c_void,
        ) -> *const c_char {
            let _ = func;
            self.find_calls += 1;
            self.last_find_wm = wm;
            self.find_ret
        }
        fn get_private_profile_int_a(
            &mut self,
            appname: &CStr,
            keyname: &CStr,
            default_value: INT,
            filename: &CStr,
        ) -> UINT {
            let _ = (appname, keyname, filename);
            self.profile_calls += 1;
            self.last_default = default_value;
            self.profile_int_ret
        }
        fn get_private_profile_string_a(
            &mut self,
            appname: &CStr,
            keyname: &CStr,
            def_val: &CStr,
            dest: LPSTR,
            len: UINT,
            filename: &CStr,
        ) -> INT {
            let _ = (appname, keyname, filename, len);
            self.profile_calls += 1;
            // Фейк реально пишет def_val в dest (как WinAPI при отсутствии ключа).
            let bytes = def_val.to_bytes_with_nul();
            if !dest.is_null() && (bytes.len() as UINT) <= len {
                // SAFETY: dest указывает на буфер вызывающего на len байт.
                unsafe {
                    std::ptr::copy_nonoverlapping(bytes.as_ptr() as *mut u8, dest as *mut u8, bytes.len());
                }
            }
            self.profile_str_ret
        }
        fn write_private_profile_string_a(
            &mut self,
            appname: &CStr,
            keyname: &CStr,
            string: &CStr,
            filename: &CStr,
        ) -> INT {
            let _ = (appname, keyname, string, filename);
            self.profile_calls += 1;
            self.write_ret
        }
        fn load_string_a(
            &mut self,
            instance: HINSTANCE,
            resource_id: UINT,
            buffer: LPSTR,
            buflen: INT,
        ) -> INT {
            let _ = (instance, resource_id, buffer, buflen);
            self.profile_calls += 1;
            self.load_string_ret
        }
    }

    #[test]
    fn load_library_delegates_and_returns_handle() {
        let mut fake = Fake { load_ret: ptr(0x1000), ..Default::default() };
        let name = CString::new("USER32.dll").unwrap();
        let h = Loader_LoadLibrary(&mut fake, &name);
        assert_eq!(h, ptr(0x1000));
        assert_eq!(fake.load_calls, 1);
        assert_eq!(fake.last_name, "USER32.dll");
    }

    #[test]
    fn get_proc_address_and_free_library_delegate() {
        let mut fake = Fake { proc_ret: ptr(0x2000), ..Default::default() };
        let name = CString::new("ExitProcess").unwrap();
        assert_eq!(Loader_GetProcAddress(&mut fake, ptr(0x1000), &name), ptr(0x2000));
        assert_eq!(fake.proc_calls, 1);
        Loader_FreeLibrary(&mut fake, ptr(0x1000));
        assert_eq!(fake.free_calls, 1);
    }

    #[test]
    fn get_dll_handle_delegates_lookup() {
        let mut wm = WineModRef::new(ptr(0x1000));
        let mut fake = Fake { lookup_ret: &mut wm, ..Default::default() };
        let got = Loader_GetDllHandle(&mut fake, ptr(0x1000));
        assert_eq!(got, &mut wm as *mut WineModRef);
        assert_eq!(fake.lookup_calls, 1);
    }

    #[test]
    fn get_func_name_null_wm_skips_find() {
        // lookup -> NULL: результат NULL, PE_FindFunctionName не вызывается.
        let mut fake = Fake::default();
        let got = Loader_GetFuncName(&mut fake, ptr(0x1000), ptr(0x3000));
        assert!(got.is_null());
        assert_eq!(fake.lookup_calls, 1);
        assert_eq!(fake.find_calls, 0);
    }

    #[test]
    fn get_func_name_found_delegates_find_with_wm() {
        let mut wm = WineModRef::new(ptr(0x1000));
        let expected = CString::new("MyFunc").unwrap();
        let mut fake = Fake {
            lookup_ret: &mut wm,
            find_ret: expected.as_ptr(),
            ..Default::default()
        };
        let got = Loader_GetFuncName(&mut fake, ptr(0x1000), ptr(0x3000));
        assert_eq!(got, expected.as_ptr());
        assert_eq!(fake.find_calls, 1);
        assert_eq!(fake.last_find_wm, &mut wm as *mut WineModRef);
    }

    #[test]
    fn get_func_name_int_always_calls_even_on_null_result() {
        let mut wm = WineModRef::new(ptr(0x1000));
        // find -> NULL: обёртка не паникует (печать "(null)"), возвращает NULL.
        let mut fake = Fake::default();
        let got = Loader_GetFuncName_int(&mut fake, &mut wm, ptr(0x3000));
        assert!(got.is_null());
        assert_eq!(fake.find_calls, 1);
        assert_eq!(fake.lookup_calls, 0); // без lookup, как в C
        // find -> имя: возвращается как есть.
        let expected = CString::new("OtherFunc").unwrap();
        fake.find_ret = expected.as_ptr();
        let got = Loader_GetFuncName_int(&mut fake, &mut wm, ptr(0x3000));
        assert_eq!(got, expected.as_ptr());
        assert_eq!(fake.find_calls, 2);
    }

    #[test]
    fn cstr_or_null_matches_glibc_printf() {
        assert_eq!(cstr_or_null(ptr::null()), "(null)");
        let s = CString::new("abc").unwrap();
        assert_eq!(cstr_or_null(s.as_ptr()), "abc");
    }

    #[test]
    fn profile_and_loadstring_wrappers_delegate() {
        let app = CString::new("app").unwrap();
        let key = CString::new("key").unwrap();
        let file = CString::new("x.ini").unwrap();
        let def = CString::new("def").unwrap();
        let val = CString::new("v").unwrap();
        let mut fake = Fake {
            profile_int_ret: 42,
            profile_str_ret: 3,
            write_ret: 1,
            load_string_ret: 5,
            ..Default::default()
        };
        assert_eq!(GetPrivateProfileIntA_(&mut fake, &app, &key, 7, &file), 42);
        assert_eq!(fake.last_default, 7);

        let mut buf = vec![0u8; 16];
        let n = GetPrivateProfileStringA_(
            &mut fake,
            &app,
            &key,
            &def,
            buf.as_mut_ptr() as LPSTR,
            16,
            &file,
        );
        assert_eq!(n, 3);
        assert_eq!(&buf[..4], b"def\0");

        assert_eq!(WritePrivateProfileStringA_(&mut fake, &app, &key, &val, &file), 1);
        assert_eq!(
            LoadStringA(&mut fake, ptr(0x4000), 101, buf.as_mut_ptr() as LPSTR, 16),
            5
        );
        assert_eq!(fake.profile_calls, 4);
    }

    #[test]
    fn local_wm_starts_null() {
        // SAFETY: ни один тест этой сборки local_wm не пишет.
        assert!(unsafe { local_wm }.is_null());
    }

    #[test]
    fn modref_list_layout_fields() {
        let mut wm = WineModRef::new(ptr(0x1000));
        let mut node = ModRefList {
            wm: &mut wm,
            next: ptr::null_mut(),
            prev: ptr::null_mut(),
        };
        assert_eq!(node.wm, &mut wm as *mut WineModRef);
        assert!(node.next.is_null() && node.prev.is_null());
        node.next = &mut node as *mut ModRefList;
        assert_eq!(unsafe { (*node.next).wm }, &mut wm as *mut WineModRef);
    }

    // --- REALIZATION: дефолты шва, Linux-бэкенд, INI-профиль ----------------

    /// Пустой бэкенд (только дефолты трейта): WinAPI-ошибки, не паники.
    struct Noop;
    impl WineLoaderBackend for Noop {}

    #[test]
    fn trait_defaults_are_winapi_errors_not_panics() {
        let mut b = Noop;
        let name = CString::new("libm.so.6").unwrap();
        let key = CString::new("k").unwrap();
        assert!(b.load_library_a(&name).is_null());
        assert!(b.get_proc_address(ptr::null_mut(), &name).is_null());
        assert!(!b.free_library(ptr(0x1000)));
        assert!(b.lookup_hmodule(ptr(0x1000)).is_null());
        assert!(b.pe_find_function_name(ptr::null_mut(), ptr(0x2000)).is_null());
        assert_eq!(b.get_private_profile_int_a(&name, &key, 7, &name), 7);
        let def = CString::new("def").unwrap();
        let mut buf = vec![0u8; 8];
        let n = b.get_private_profile_string_a(&name, &key, &def, buf.as_mut_ptr() as LPSTR, 8, &name);
        assert_eq!(n, 3);
        assert_eq!(&buf[..4], b"def\0");
        assert_eq!(b.write_private_profile_string_a(&name, &key, &def, &name), 0);
        assert_eq!(b.load_string_a(ptr(0x4000), 1, buf.as_mut_ptr() as LPSTR, 8), 0);
    }

    /// Настоящий dlopen/dlsym/dlclose + lookup + dladdr-имя (libm -> sin).
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_backend_dlopen_dlsym_dladdr_roundtrip() {
        let mut b = LinuxWineLoaderBackend::new();
        let libm = CString::new("libm.so.6").unwrap();
        let sin = CString::new("sin").unwrap();
        let handle = Loader_LoadLibrary(&mut b, &libm);
        assert!(!handle.is_null(), "dlopen libm.so.6: {}", b.last_error());
        let sin_addr = Loader_GetProcAddress(&mut b, handle, &sin);
        assert!(!sin_addr.is_null());
        let missing = CString::new("no_such_symbol_w3b089").unwrap();
        assert!(Loader_GetProcAddress(&mut b, handle, &missing).is_null());

        // lookup по хэндлу: modref с module == handle.
        let wm = Loader_GetDllHandle(&mut b, handle);
        assert!(!wm.is_null());
        assert_eq!(unsafe { (*wm).module }, handle);

        // dladdr: точный адрес -> "sin" (копируем до FreeLibrary).
        let via_get_func_name = Loader_GetFuncName(&mut b, handle, sin_addr);
        assert!(!via_get_func_name.is_null());
        let found = unsafe { CStr::from_ptr(via_get_func_name) }
            .to_string_lossy()
            .into_owned();
        // glibc `sin` — IFUNC: dladdr называет реализацию (sinf64...),
        // поэтому проверяем префикс, а не точную строку.
        assert!(found.starts_with("sin"), "dladdr name: {found}");
        let via_int = Loader_GetFuncName_int(&mut b, wm, sin_addr);
        assert_eq!(via_int, via_get_func_name);
        // Внутренняя точка функции — не точный экспорт: NULL.
        let interior = (sin_addr as usize + 4) as *mut c_void;
        assert!(b.pe_find_function_name(wm, interior).is_null());
        assert!(b.pe_find_function_name(ptr::null_mut(), sin_addr).is_null());
        assert!(b.pe_find_function_name(wm, ptr::null_mut()).is_null());

        Loader_FreeLibrary(&mut b, handle);
        // После выгрузки modref из реестра уже нет.
        assert!(b.lookup_hmodule(handle).is_null());
    }

    /// Чужой модуль: dladdr находит имя, но база не того модуля -> NULL.
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_pe_find_rejects_other_module() {
        let mut b = LinuxWineLoaderBackend::new();
        let libm = CString::new("libm.so.6").unwrap();
        let libc = CString::new("libc.so.6").unwrap();
        let sin = CString::new("sin").unwrap();
        let h_m = Loader_LoadLibrary(&mut b, &libm);
        let h_c = Loader_LoadLibrary(&mut b, &libc);
        assert!(!h_m.is_null() && !h_c.is_null());
        let sin_addr = Loader_GetProcAddress(&mut b, h_m, &sin);
        assert!(!sin_addr.is_null());
        let wm_c = b.lookup_hmodule(h_c);
        assert!(!wm_c.is_null());
        assert!(b.pe_find_function_name(wm_c, sin_addr).is_null());
        Loader_FreeLibrary(&mut b, h_m);
        Loader_FreeLibrary(&mut b, h_c);
    }

    /// Lookup по базе загрузки (Wine-вариант HMODULE) находит тот же modref.
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_lookup_by_base_address() {
        let mut b = LinuxWineLoaderBackend::new();
        let libm = CString::new("libm.so.6").unwrap();
        let handle = Loader_LoadLibrary(&mut b, &libm);
        assert!(!handle.is_null());
        let wm = b.lookup_hmodule(handle);
        assert!(!wm.is_null());
        let base = *b.by_base.keys().next().expect("base registered");
        let wm2 = b.lookup_hmodule(base as *mut c_void);
        assert_eq!(wm2, wm);
        Loader_FreeLibrary(&mut b, handle);
        assert!(b.lookup_hmodule(base as *mut c_void).is_null());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_missing_library_null_and_no_crash_on_bogus_ptrs() {
        let mut b = LinuxWineLoaderBackend::new();
        let nope = CString::new("no_such_lib_w3b089_xyz.so").unwrap();
        assert!(Loader_LoadLibrary(&mut b, &nope).is_null());
        assert!(!b.last_error().is_empty(), "dlerror captured");
        // Произвольные указатели: lookup/free не разыменовывают их.
        assert!(b.lookup_hmodule(ptr(0x1000)).is_null());
        assert!(!b.free_library(ptr(0x1000)));
        assert!(b.lookup_hmodule(ptr::null_mut()).is_null());
        assert!(!b.free_library(ptr::null_mut()));
    }

    /// LoadStringA у Linux-бэкенда — шов (resource.c): 0, буфер цел.
    #[test]
    fn linux_load_string_is_seam_zero() {
        let mut b = LinuxWineLoaderBackend::new();
        let mut buf = vec![0xAAu8; 8];
        let n = LoadStringA(&mut b, ptr(0x4000), 101, buf.as_mut_ptr() as LPSTR, 8);
        assert_eq!(n, 0);
        assert!(buf.iter().all(|&x| x == 0xAA));
    }

    /// Настоящий INI: запись, чтение, обновление, регистронезависимость,
    /// отсутствующие ключ/файл -> default.
    #[test]
    fn linux_profile_ini_roundtrip() {
        let path = std::env::temp_dir().join(format!(
            "w3b089_profile_{}.ini",
            std::process::id()
        ));
        let _ = fs::remove_file(&path);
        let file = CString::new(path.to_str().unwrap()).unwrap();
        let mut b = LinuxWineLoaderBackend::new();

        let app = CString::new("Engine").unwrap();
        let port = CString::new("port").unwrap();
        let v8080 = CString::new("8080").unwrap();
        assert_eq!(
            WritePrivateProfileStringA_(&mut b, &app, &port, &v8080, &file),
            1
        );
        assert_eq!(GetPrivateProfileIntA_(&mut b, &app, &port, 7, &file), 8080);

        // Регистр секции/ключа не важен.
        let app_up = CString::new("ENGINE").unwrap();
        let port_up = CString::new("PORT").unwrap();
        assert_eq!(GetPrivateProfileIntA_(&mut b, &app_up, &port_up, 7, &file), 8080);

        // Обновление на месте + вторая секция.
        let v9090 = CString::new("9090").unwrap();
        assert_eq!(WritePrivateProfileStringA_(&mut b, &app, &port, &v9090, &file), 1);
        let host = CString::new("host").unwrap();
        let local = CString::new("localhost").unwrap();
        assert_eq!(WritePrivateProfileStringA_(&mut b, &app, &host, &local, &file), 1);
        assert_eq!(GetPrivateProfileIntA_(&mut b, &app, &port, 7, &file), 9090);

        let mut buf = vec![0u8; 32];
        let n = GetPrivateProfileStringA_(
            &mut b, &app, &host,
            &CString::new("def").unwrap(),
            buf.as_mut_ptr() as LPSTR, 32, &file,
        );
        assert_eq!(n, 9);
        assert_eq!(&buf[..10], b"localhost\0");

        // Отсутствующий ключ: строка -> def, int -> default.
        let absent = CString::new("absent").unwrap();
        let def = CString::new("fallback").unwrap();
        let n = GetPrivateProfileStringA_(
            &mut b, &app, &absent, &def, buf.as_mut_ptr() as LPSTR, 32, &file,
        );
        assert_eq!(n, 8);
        assert_eq!(&buf[..9], b"fallback\0");
        assert_eq!(GetPrivateProfileIntA_(&mut b, &app, &absent, 7, &file), 7);

        // Нечисловое значение — atoi: 0 (как в оригинале).
        assert_eq!(WritePrivateProfileStringA_(&mut b, &app, &host, &v8080, &file), 1);
        assert_eq!(GetPrivateProfileIntA_(&mut b, &app, &host, 7, &file), 8080);
        assert_eq!(
            WritePrivateProfileStringA_(&mut b, &app, &host, &local, &file),
            1
        );
        assert_eq!(GetPrivateProfileIntA_(&mut b, &app, &host, 7, &file), 0);

        // Отсутствующий файл: int -> default.
        let missing = CString::new("/nonexistent_w3b089_dir/x.ini").unwrap();
        assert_eq!(GetPrivateProfileIntA_(&mut b, &app, &port, 42, &missing), 42);

        // Битые имена -> 0.
        let bad = CString::new("a]b").unwrap();
        assert_eq!(WritePrivateProfileStringA_(&mut b, &bad, &port, &v8080, &file), 0);

        let _ = fs::remove_file(&path);
    }
}
