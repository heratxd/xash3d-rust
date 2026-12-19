//! Порт `xash3d/loader/module.c` (685 строк) — ядро Wine-загрузчика модулей:
//! список `WINE_MODREF` (`local_wm`), attach/detach, `LoadLibraryExA`/`A`,
//! `FreeLibrary`, `GetProcAddress`/`MODULE_GetProcAddress`.
//!
//! В C сам `module.c` PE/ELF не парсит: делегирует в `pe_image.c`
//! (`PE_LoadLibraryExA`, `PE_InitDLL`, `PE_FindExportedFunction`, …) и
//! `elfdll.c` (`ELFDLL_LoadLibraryExA`, `dlsym`). Поэтому здесь:
//! * логика `module.c` портирована точно (включая quirks, см. NEEDS в SUMMARY);
//! * PE/ELF-парсинг на байтовых срезах (`parse_pe_*`, `parse_elf_*`,
//!   `pe_export_lookup`, `elf_dynsym_symbols`, …) — реальный, без аллокаций
//!   образа в рантайме ОС; именно он обслуживает `GetProcAddress`/`FindNear`,
//!   когда у модуля заполнен `image`;
//! * всё, что требует ОС (mmap PE, вызов DllMain, dlopen/dlsym, выгрузка,
//!   garbage collection), — за локальным трейтом [`ModuleBackend`]; дефолты
//!   трейта нейтральны — null/0/false/None/no-op (ими пользуется только
//!   [`TodoBackend`]), а конкретный Linux-бэкенд [`LinuxBackend`]
//!   переопределяет все 8 методов реальным FFI/парсингом (список и швы —
//!   в SUMMARY.md, раздел REALIZATION).
//!
//! LOCAL / dedup: минимальные Win32-типы (`HMODULE`/`HANDLE`/`FARPROC` как
//! `usize`-адреса, `WIN_BOOL=i32`, `DWORD=u32`, `HFILE=i32`), константы
//! `WINE_MODREF_*`, `MODULE32_*`, `DLL_PROCESS_*` и коды ошибок — дублируют
//! одноимённые определения других батчей; при слиянии свести к одному модулю.

// ---------------------------------------------------------------------------
// Минимальные типы и константы (LOCAL / dedup)
// ---------------------------------------------------------------------------

/// `typedef int WIN_BOOL;` (wine/windef.h:148). TRUE=1, FALSE=0.
pub type WinBool = i32;
pub const TRUE: WinBool = 1;
pub const FALSE: WinBool = 0;
/// `typedef unsigned long DWORD;` — значимы младшие 32 бита.
pub type Dword = u32;
/// Адреса/хэндлы в C: `HMODULE`/`HANDLE`/`FARPROC` — указатели; 0 = NULL.
pub type Hmodule = usize;
pub type Handle = usize;
pub type Farproc = usize;
/// `HFILE` — int-дескриптор (в module.c параметр нигде не используется).
pub type Hfile = i32;
pub type Lpvoid = usize;

// MODULE32_TYPE (wine/module.h:79-83)
pub const MODULE32_PE: u32 = 1;
pub const MODULE32_ELF: u32 = 2;
pub const MODULE32_ELFDLL: u32 = 3;

// WINE_MODREF flags (wine/module.h:109-114)
pub const WINE_MODREF_INTERNAL: i32 = 0x0000_0001;
pub const WINE_MODREF_NO_DLL_CALLS: i32 = 0x0000_0002;
pub const WINE_MODREF_PROCESS_ATTACHED: i32 = 0x0000_0004;
pub const WINE_MODREF_LOAD_AS_DATAFILE: i32 = 0x0000_0010;
pub const WINE_MODREF_DONT_RESOLVE_REFS: i32 = 0x0000_0020;
pub const WINE_MODREF_MARKER: i32 = 0x8000_0000u32 as i32;

// DllEntryProc reasons (wine/winnt.h:20-23)
pub const DLL_PROCESS_DETACH: u32 = 0;
pub const DLL_PROCESS_ATTACH: u32 = 1;
pub const DLL_THREAD_ATTACH: u32 = 2;
pub const DLL_THREAD_DETACH: u32 = 3;
/// Текстовые имена из `MODULE_InitDll` (только под `#ifdef DEBUG` в C).
pub const DLL_TYPE_NAMES: [&str; 4] = [
    "PROCESS_DETACH",
    "PROCESS_ATTACH",
    "THREAD_ATTACH",
    "THREAD_DETACH",
];

// Коды ошибок Win32 (wine/winerror.h), используемые в module.c
pub const ERROR_FILE_NOT_FOUND: u32 = 2;
pub const ERROR_INVALID_HANDLE: u32 = 6;
pub const ERROR_INVALID_PARAMETER: u32 = 87;
pub const ERROR_PROC_NOT_FOUND: u32 = 127;
pub const ERROR_DLL_INIT_FAILED: u32 = 1114;

// ---------------------------------------------------------------------------
// WINE_MODREF
// ---------------------------------------------------------------------------

/// Порт `struct wine_modref` (wine/module.h:85-107), усечённый до полей,
/// нужных `module.c`.
///
/// Отличия от C (осознанные, для безопасного Rust):
/// * `next`/`prev` самого `WINE_MODREF` не перенесены — `module.c` ими не
///   пользуется, список ведётся отдельными узлами `modref_list` (см.
///   [`ModuleLoader::mods`], голова списка = последний элемент).
/// * union `binfmt { PE_MODREF pe; ELF_MODREF elf; }` заменён полем [`image`]
///   — байтами загруженного образа (в C указатели внутрь mmap-имаджа).
///   Пустой `image` = «байты не в самом modref», тогда поиск экспортов
///   делегируется [`ModuleBackend`]; у [`LinuxBackend`] байты лежат в его
///   собственном storage, ключ — `module` (адрес mmap / буфера).
/// * `deps` — C хранит `WINE_MODREF**`; здесь хэндлы (`HMODULE`) зависимостей.
///   Рекурсивный attach по `deps` в C закомментирован (module.c:244-247),
///   поэтому поле чисто информационное.
#[derive(Clone, Debug, Default)]
pub struct WineModref {
    /// Сырое `MODULE32_TYPE` (1=PE, 2=ELF, 3=ELFDLL); неизвестные значения
    /// нужны, чтобы ветка `default` в init/get-proc работала как в C.
    pub module_type: u32,
    /// База загруженного модуля (`wm->module`).
    pub module: Hmodule,
    pub flags: i32,
    pub ref_count: i32,
    pub filename: String,
    pub modname: String,
    pub short_filename: String,
    pub short_modname: String,
    /// Зависимости (хэндлы). В module.c рекурсия по ним отключена.
    pub deps: Vec<Hmodule>,
    /// Байты образа (файл/секции после mmap). Пусто = нет (см. выше).
    pub image: Vec<u8>,
}

impl WineModref {
    pub fn new(module_type: u32, module: Hmodule, filename: &str, modname: &str) -> Self {
        WineModref {
            module_type,
            module,
            flags: 0,
            ref_count: 0,
            short_filename: filename.to_string(),
            short_modname: modname.to_string(),
            filename: filename.to_string(),
            modname: modname.to_string(),
            deps: Vec::new(),
            image: Vec::new(),
        }
    }
    pub fn is_pe(&self) -> bool {
        self.module_type == MODULE32_PE
    }
    pub fn is_elf(&self) -> bool {
        self.module_type == MODULE32_ELF
    }
}

// ---------------------------------------------------------------------------
// Трейт бэкенда: всё ОС-специфичное — нейтральные дефолты
// ---------------------------------------------------------------------------

/// Аргумент `GetProcAddress`: в C это один `LPCSTR`, где `HIWORD(ptr)==0`
/// означает ordinal (`MAKEINTRESOURCEA(ord)`). Здесь честный enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcAddressArg<'a> {
    Name(&'a str),
    Ordinal(u16),
}
impl<'a> ProcAddressArg<'a> {
    pub fn name(self) -> Option<&'a str> {
        match self {
            ProcAddressArg::Name(n) => Some(n),
            ProcAddressArg::Ordinal(_) => None,
        }
    }
    pub fn is_ordinal(self) -> bool {
        matches!(self, ProcAddressArg::Ordinal(_))
    }
}

/// Всё, что в оригинале живёт в `pe_image.c` / `elfdll.c` / ОС: вызов
/// DllMain, mmap PE, dlopen, выгрузка, `dlsym`, `my_garbagecollection()`.
/// Дефолтные реализации нейтральны (null/0/false/None/no-op — для бэкендов
/// без переопределения, напр. [`TodoBackend`]); конкретный [`LinuxBackend`]
/// (только Linux) переопределяет все методы реальным кодом (mmap/dlopen/dlsym
/// FFI extern +
/// парсинг по срезам storage; исполнение PE-кода — задокументированный шов,
/// см. `pe_init_dll` у `LinuxBackend`).
/// `ModuleLoader` с заполненным `WineModref::image` обходится без бэкенда
/// для `GetProcAddress`/`FindNearFunctionName` (реальный парсинг ниже).
pub trait ModuleBackend {
    /// `PE_InitDLL(wm, type, lpReserved)` — mmap уже сделан, здесь вызов
    /// экспортированного DllMain по загруженному образу.
    fn pe_init_dll(&mut self, _wm: &mut WineModref, _ty: u32, _reserved: Lpvoid) -> bool {
        false
    }
    /// `PE_LoadLibraryExA(path, flags)` — открыть файл, смапить секции,
    /// применить релоки, создать `WINE_MODREF`.
    fn pe_load_library_ex_a(&mut self, _path: &str, _flags: Dword) -> Option<WineModref> {
        None
    }
    /// `ELFDLL_LoadLibraryExA(path, flags)` — dlopen + создание modref.
    fn elf_load_library_ex_a(&mut self, _path: &str, _flags: Dword) -> Option<WineModref> {
        None
    }
    /// `PE_UnloadLibrary(wm)` — отмапить образ. В C вызывается даже для
    /// ELF-модулей (module.c:361), сохранено как есть.
    fn pe_unload_library(&mut self, _wm: &WineModref) {}
    /// `PE_FindExportedFunction(wm, func, snoop)` по живому образу.
    /// Вызывается только когда `wm.image` пуст; иначе — реальный парсинг.
    fn pe_find_exported_function(
        &mut self,
        _wm: &WineModref,
        _func: &ProcAddressArg<'_>,
        _snoop: bool,
    ) -> Farproc {
        0
    }
    /// `PE_FindNearFunctionName(wm, addr)` по живому образу.
    fn pe_find_near_function_name(&mut self, _wm: &WineModref, _addr: Farproc) -> Option<String> {
        None
    }
    /// `dlsym(handle, name)` для ELF-модулей.
    fn elf_dlsym(&mut self, _wm: &WineModref, _name: &str) -> Farproc {
        0
    }
    /// `my_garbagecollection()` — внешняя; в C зовётся из `FreeLibrary`,
    /// когда список опустел.
    fn garbage_collection(&mut self) {}
}

/// Бэкенд «ничего не умеет»: пустой impl поверх нейтральных дефолтов трейта
/// (null/0/false/None/no-op). Удобен для тестов чистых веток (skip-флаги,
/// ELF init, парсинг).
#[derive(Debug, Default)]
pub struct TodoBackend;
impl ModuleBackend for TodoBackend {}

// ---------------------------------------------------------------------------
// LinuxBackend — конкретный Linux-бэкенд (mmap PE / dlopen ELF, FFI extern)
// ---------------------------------------------------------------------------

/// Конкретный Linux-бэкенд для [`ModuleBackend`]: переопределяет ВСЕ 8
/// методов трейта настоящим кодом, без единого стаба:
///
/// * `pe_load_library_ex_a` — `open` + файловый `mmap`
///   (`PROT_EXEC|PROT_WRITE|PROT_READ`, `MAP_PRIVATE` — как `FILE_dommap`
///   вызовы в `PE_LoadImage`, но БЕЗ `MAP_FIXED` по `ImageBase`), валидация
///   существующим PE-парсером, storage в бэкенде (`WineModref::image` пуст —
///   zero-copy). Если `mmap` упал (noexec и т.п.) — fallback: owned
///   `Vec<u8>` с прочитанным файлом (тот же парсер, та же система storage).
/// * `pe_unload_library` — `munmap` / drop буфера / `dlclose` ELF-хэндла,
///   только для того, что реально лежит в storage; чужие/уже выгруженные
///   `module` — no-op (повторный вызов по клону `WineModref` безопасен).
/// * `elf_load_library_ex_a` — `dlopen(..., RTLD_LAZY)` (+ поиск по
///   `codec_path`, аналог `ELFDLL_dlopen` из `elfdll.c`).
/// * `elf_dlsym` — `dlsym` по storage-хэндлу, с корректным протоколом
///   `dlerror()` до/после (NULL-символ ≠ ошибка).
/// * `pe_find_exported_function` / `pe_find_near_function_name` — реальный
///   парсинг среза байт из storage (fallback — `WineModref::image`).
/// * `pe_init_dll` — ЧАСТИЧНО: предусловие C (`IMAGE_FILE_DLL` + ненулевой
///   entrypoint) воспроизведено, но само исполнение PE-кода на Linux-хосте
///   НЕ делается (см. док. метода): возвращает `false` + счётчик.
/// * `garbage_collection` — выгрузка ВСЕГО storage (осиротевшие записи),
///   аналог `my_garbagecollection` в пределах этого бэкенда (registry/TLS
///   из `win32.c` в крейте нет).
///
/// Швы (осознанно): нет `MAP_FIXED` по preferred `ImageBase`,
/// нет посекционного маппинга/релоков/фиксапа импортов (`PE_CreateModule` —
/// другой батч), Win32-флаги `LoadLibraryExA` игнорируются (в C тот же FIXME),
/// PE-forwarder'ы бэкенд не резолвит (нет ссылки на `ModuleLoader`; это умеет
/// `ModuleLoader::pe_export_by_image` при заполненном `image`).
#[cfg(target_os = "linux")]
#[derive(Debug, Default)]
pub struct LinuxBackend {
    /// Analog `codec_path` (`ELFDLL_dlopen`): двоеточно-разделённый список
    /// каталогов дополнительного поиска `.so` для голых (без `/`) имён.
    pub codec_path: String,
    /// PE-образы по ключу `module` (адрес mmap либо адрес owned-буфера).
    pe_images: std::collections::HashMap<Hmodule, LinuxPeStorage>,
    /// dlopen-хэндлы ELF по ключу `module` (= сам хэндл как `usize`).
    dl_handles: std::collections::HashMap<Hmodule, *mut std::os::raw::c_void>,
    last_dl_error: Option<String>,
    last_os_errno: Option<i32>,
    gc_calls: usize,
    dll_main_unsupported_calls: usize,
}

/// Чем реально владеет бэкенд для одного PE-модуля.
#[cfg(target_os = "linux")]
#[derive(Debug)]
enum LinuxPeStorage {
    /// Файловый mmap: адрес + длина для `munmap`.
    Mapped {
        addr: *mut std::os::raw::c_void,
        len: usize,
    },
    /// Fallback, когда `mmap` недоступен: файл прочитан в память целиком.
    /// Указатель на буфер стабилен, пока запись в storage (Vec не двигается).
    Owned(Vec<u8>),
}

#[cfg(target_os = "linux")]
const LF_RTLD_LAZY: std::os::raw::c_int = 1;
#[cfg(target_os = "linux")]
const LF_PROT_READ: std::os::raw::c_int = 1;
#[cfg(target_os = "linux")]
const LF_PROT_WRITE: std::os::raw::c_int = 2;
#[cfg(target_os = "linux")]
const LF_PROT_EXEC: std::os::raw::c_int = 4;
#[cfg(target_os = "linux")]
const LF_MAP_PRIVATE: std::os::raw::c_int = 2;
#[cfg(target_os = "linux")]
const LF_MAP_FAILED: *mut std::os::raw::c_void = -1isize as *mut std::os::raw::c_void;
/// `IMAGE_FILE_DLL` (wine/winnt.h) — бит характеристик из `PE_InitDLL`.
#[cfg(target_os = "linux")]
const LF_IMAGE_FILE_DLL: u16 = 0x2000;

#[cfg(target_os = "linux")]
#[link(name = "dl")]
extern "C" {
    fn dlopen(
        filename: *const std::os::raw::c_char,
        flags: std::os::raw::c_int,
    ) -> *mut std::os::raw::c_void;
    fn dlsym(
        handle: *mut std::os::raw::c_void,
        symbol: *const std::os::raw::c_char,
    ) -> *mut std::os::raw::c_void;
    fn dlclose(handle: *mut std::os::raw::c_void) -> std::os::raw::c_int;
    fn dlerror() -> *mut std::os::raw::c_char;
}

#[cfg(target_os = "linux")]
extern "C" {
    fn mmap(
        addr: *mut std::os::raw::c_void,
        length: usize,
        prot: std::os::raw::c_int,
        flags: std::os::raw::c_int,
        fd: std::os::raw::c_int,
        offset: i64,
    ) -> *mut std::os::raw::c_void;
    fn munmap(
        addr: *mut std::os::raw::c_void,
        length: usize,
    ) -> std::os::raw::c_int;
}

/// Порт `get_sobasename` (`elfdll.c:115-147`): basename после последнего
/// `/` (или `\` после него / без `/`), без расширения (последняя `.`),
/// в нижнем регистре. Quirk C сохранён: `libm.so.6` → `libm.so`.
#[cfg(target_os = "linux")]
fn linux_elf_sobasename(path: &str) -> String {
    let base_start = match path.rfind('/') {
        Some(slash) => match path[slash + 1..].rfind('\\') {
            Some(bs) => slash + 1 + bs + 1,
            None => slash + 1,
        },
        None => match path.rfind('\\') {
            Some(bs) => bs + 1,
            None => 0,
        },
    };
    let base = &path[base_start..];
    let stem = match base.rfind('.') {
        Some(dot) => &base[..dot],
        None => base,
    };
    stem.to_ascii_lowercase()
}

/// Кандидаты `dlopen` для ELF-загрузки. Порядок: путь как дан (если в нём
/// есть `/`, `\` или он уже выглядит как `.so*` — явный путь/soname не
/// должен терять каталог от трансформации), затем C-трансформация
/// `get_sobasename(path) + ".so"` (как в `ELFDLL_LoadLibraryExA`).
/// Дубликаты схлопываются. Примеры: `divx.dll` → `[divx.so]`;
/// `libm.so.6` → `[libm.so.6, libm.so.so]`; `/a/libx.so` →
/// `[/a/libx.so, libx.so]`.
#[cfg(target_os = "linux")]
fn linux_elf_load_candidates(path: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if path.contains('/') || path.contains('\\') || path.contains(".so") {
        out.push(path.to_string());
    }
    let soname = format!("{}.so", linux_elf_sobasename(path));
    if !out.iter().any(|c| c == &soname) {
        out.push(soname);
    }
    out
}

/// Дополнительные кандидаты из `codec_path` для голого имени (аналог цикла
/// по `codec_path` в `ELFDLL_dlopen`): пустой сегмент → само имя, иначе
/// `сегмент/имя` (без двойного слэша на стыке — расхождение косметическое).
#[cfg(target_os = "linux")]
fn linux_extra_ld_candidates(codec_path: &str, name: &str) -> Vec<String> {
    if codec_path.is_empty() {
        return Vec::new();
    }
    codec_path
        .split(':')
        .map(|seg| {
            if seg.is_empty() {
                name.to_string()
            } else if seg.ends_with('/') {
                format!("{seg}{name}")
            } else {
                format!("{seg}/{name}")
            }
        })
        .collect()
}

/// Basename для `modname` (в C `PE_CreateModule` режет только по `\`;
/// здесь режем и по `/` — Linux-пути, расхождение задокументировано).
#[cfg(target_os = "linux")]
fn linux_basename(path: &str) -> &str {
    match path.rfind(|c| c == '/' || c == '\\') {
        Some(sep) => &path[sep + 1..],
        None => path,
    }
}

#[cfg(target_os = "linux")]
impl LinuxBackend {
    pub fn new() -> Self {
        Self::default()
    }
    /// Бэкенд с заданным `codec_path` (двоеточно-разделённые каталоги).
    pub fn with_codec_path(codec_path: impl Into<String>) -> Self {
        LinuxBackend {
            codec_path: codec_path.into(),
            ..Self::default()
        }
    }

    /// Текст последней ошибки dlopen/dlsym (копия `dlerror()`), если была.
    pub fn last_dl_error(&self) -> Option<&str> {
        self.last_dl_error.as_deref()
    }
    /// `errno` последней упавшей ОС-операции бэкенда (open/mmap/munmap…).
    pub fn last_os_errno(&self) -> Option<i32> {
        self.last_os_errno
    }
    /// Сколько раз вызывался `garbage_collection`.
    pub fn garbage_collection_calls(&self) -> usize {
        self.gc_calls
    }
    /// Сколько раз `pe_init_dll` встретил настоящий DllMain/entrypoint,
    /// который этот бэкенд исполнить не может (шов, см. док. метода).
    pub fn unsupported_dll_main_calls(&self) -> usize {
        self.dll_main_unsupported_calls
    }
    /// Число PE-образов в storage.
    pub fn pe_mapping_count(&self) -> usize {
        self.pe_images.len()
    }
    /// Число dlopen-хэндлов в storage.
    pub fn dl_handle_count(&self) -> usize {
        self.dl_handles.len()
    }
    /// Срез байт PE-образа из storage по ключу `module`.
    ///
    /// # Safety-не контракт
    /// Для `Mapped` срез получен из живого файлового mmap; пока запись в
    /// storage, адрес валиден. Внешняя правка/усечение файла другим
    /// процессом может дать SIGBUS (известный риск любого mmap).
    pub fn pe_image_slice(&self, module: Hmodule) -> Option<&[u8]> {
        match self.pe_images.get(&module) {
            Some(LinuxPeStorage::Mapped { addr, len }) => {
                // SAFETY: запись в storage => mapping жив и `len` байт.
                Some(unsafe { std::slice::from_raw_parts(*addr as *const u8, *len) })
            }
            Some(LinuxPeStorage::Owned(bytes)) => Some(bytes),
            None => None,
        }
    }
    /// dlopen-хэндл (`module` для ELF = хэндл как `usize`), если в storage.
    pub fn dl_handle(&self, module: Hmodule) -> Option<Hmodule> {
        self.dl_handles.get(&module).map(|&h| h as usize)
    }

    /// Байты образа для `wm`: сначала storage этого бэкенда, затем
    /// `wm.image` (модуль, собранный не через `pe_load_library_ex_a`).
    fn pe_bytes<'a>(&'a self, wm: &'a WineModref) -> Option<&'a [u8]> {
        if let Some(slice) = self.pe_image_slice(wm.module) {
            return Some(slice);
        }
        if !wm.image.is_empty() {
            return Some(&wm.image);
        }
        None
    }

    fn note_os_error(&mut self) {
        self.last_os_errno = std::io::Error::last_os_error().raw_os_error();
    }

    /// Один `dlopen` с протоколом `dlerror`: перед вызовом очистить stale,
    /// при провале скопировать текст ошибки в `last_dl_error`.
    fn try_dlopen(&mut self, candidate: &str) -> Option<*mut std::os::raw::c_void> {
        use std::ffi::CString;
        let cname = match CString::new(candidate) {
            Ok(c) => c,
            Err(_) => {
                self.last_dl_error = Some("dlopen: interior NUL in name".into());
                return None;
            }
        };
        // SAFETY: FFI-вызовы dlopen/dlerror по правилам libdl.
        unsafe {
            let _ = dlerror();
        }
        let handle = unsafe { dlopen(cname.as_ptr(), LF_RTLD_LAZY) };
        if handle.is_null() {
            let err = unsafe { dlerror() };
            self.last_dl_error = Some(if err.is_null() {
                "dlopen failed (dlerror returned NULL)".into()
            } else {
                // SAFETY: dlerror-строка живёт до следующего dl-вызова;
                // копируем сразу.
                unsafe { std::ffi::CStr::from_ptr(err) }
                    .to_string_lossy()
                    .into_owned()
            });
            return None;
        }
        self.last_dl_error = None;
        Some(handle)
    }

    /// Аналог `ELFDLL_dlopen`: сначала кандидаты как есть, для голых имён —
    /// ещё и с префиксами из `codec_path`.
    fn elfdll_dlopen(
        &mut self,
        candidates: &[String],
    ) -> Option<*mut std::os::raw::c_void> {
        for cand in candidates {
            if let Some(h) = self.try_dlopen(cand) {
                return Some(h);
            }
            if !cand.contains('/') {
                for joined in linux_extra_ld_candidates(&self.codec_path, cand) {
                    if let Some(h) = self.try_dlopen(&joined) {
                        return Some(h);
                    }
                }
            }
        }
        None
    }

    /// Снять одну запись PE из storage и освободить её (`munmap`/drop).
    fn release_pe(&mut self, module: Hmodule) -> bool {
        match self.pe_images.remove(&module) {
            Some(LinuxPeStorage::Mapped { addr, len }) => {
                // SAFETY: addr/len — из нашего mmap, запись уже снята.
                let rc = unsafe { munmap(addr, len) };
                if rc != 0 {
                    self.note_os_error();
                }
                true
            }
            Some(LinuxPeStorage::Owned(_bytes)) => true, // Vec дропнулся выше
            None => false,
        }
    }
}

#[cfg(target_os = "linux")]
impl ModuleBackend for LinuxBackend {
    /// `PE_LoadLibraryExA` (pe_image.c:963) в Linux-исполнении:
    /// `open(O_RDONLY)` → файловый `mmap(0, len, PROT_EXEC|PROT_WRITE|
    /// PROT_READ, MAP_PRIVATE, fd, 0)` (те же prot из `FILE_dommap`-вызовов
    /// `PE_LoadImage`; без `MAP_FIXED`/`VirtualAlloc` по `ImageBase`) →
    /// валидация `parse_pe_header` → storage. Файл закрывается сразу после
    /// mmap (как `close(hFile)` в C после `PE_CreateModule`). Fallback при
    /// упавшем `mmap`: файл целиком в owned-буфер storage (шов задокументирован
    /// в шапке `LinuxBackend`). Нет: посекционного маппинга, релоков, импорта;
    /// Win32-`flags` игнорируются (C: `FIXME: handle the flags`).
    /// `wm.module` = адрес mapping/буфера, `wm.image` остаётся пустым.
    fn pe_load_library_ex_a(&mut self, path: &str, _flags: Dword) -> Option<WineModref> {
        use std::io::Read;
        use std::os::unix::io::AsRawFd;

        let mut file = match std::fs::File::open(path) {
            Ok(f) => f,
            Err(_) => {
                self.note_os_error();
                return None;
            }
        };
        let len = match file.metadata() {
            Ok(m) => m.len(),
            Err(_) => {
                self.note_os_error();
                return None;
            }
        };
        if len == 0 {
            return None;
        }
        let len_usize = usize::try_from(len).ok()?;

        // --- основной путь: файловый mmap ---------------------------------
        // SAFETY: fd валиден, offset=0 выровнен, len из metadata файла.
        let ptr = unsafe {
            mmap(
                std::ptr::null_mut(),
                len_usize,
                LF_PROT_READ | LF_PROT_WRITE | LF_PROT_EXEC,
                LF_MAP_PRIVATE,
                file.as_raw_fd(),
                0,
            )
        };
        if ptr != LF_MAP_FAILED && !ptr.is_null() {
            // SAFETY: успешный mmap покрывает [ptr, ptr+len_usize).
            let slice =
                unsafe { std::slice::from_raw_parts(ptr as *const u8, len_usize) };
            if parse_pe_header(slice).is_ok() {
                self.pe_images.insert(
                    ptr as usize,
                    LinuxPeStorage::Mapped {
                        addr: ptr,
                        len: len_usize,
                    },
                );
                return Some(WineModref::new(
                    MODULE32_PE,
                    ptr as usize,
                    path,
                    linux_basename(path),
                ));
            }
            // Не PE (или битый заголовок): отмапить и честно вернуть None.
            let rc = unsafe { munmap(ptr, len_usize) };
            if rc != 0 {
                self.note_os_error();
            }
            return None;
        }
        self.note_os_error();

        // --- fallback: owned-буфер (mmap недоступен, напр. noexec) -------
        let mut bytes = Vec::new();
        if file.read_to_end(&mut bytes).is_err() {
            self.note_os_error();
            return None;
        }
        if parse_pe_header(&bytes).is_err() {
            return None;
        }
        let module = bytes.as_ptr() as usize;
        self.pe_images.insert(module, LinuxPeStorage::Owned(bytes));
        Some(WineModref::new(
            MODULE32_PE,
            module,
            path,
            linux_basename(path),
        ))
    }

    /// `ELFDLL_LoadLibraryExA` (elfdll.c:236): soname-кандидаты →
    /// `dlopen(RTLD_LAZY)` (+ `codec_path`-поиск), modref типа ELF с
    /// `module` = указатель хэндла (в C `(int)dlhandle` — усечение до int
    /// на 64 битах не воспроизводим, храним полный указатель).
    fn elf_load_library_ex_a(&mut self, path: &str, _flags: Dword) -> Option<WineModref> {
        let candidates = linux_elf_load_candidates(path);
        let handle = self.elfdll_dlopen(&candidates)?;
        let module = handle as usize;
        self.dl_handles.insert(module, handle);
        Some(WineModref::new(
            MODULE32_ELF,
            module,
            path,
            linux_basename(path),
        ))
    }

    /// `PE_UnloadLibrary` (pe_image.c:1002): `munmap` PE-storage.
    /// Для ELF-модулей C зовёт эту же функцию, а `ELFDLL_UnloadLibrary`
    /// пуста; здесь ELF-storage честно `dlclose`-ится (расхождение
    /// задокументировано). Записей вне storage не касается (no-op).
    fn pe_unload_library(&mut self, wm: &WineModref) {
        if self.release_pe(wm.module) {
            return;
        }
        if let Some(handle) = self.dl_handles.remove(&wm.module) {
            // SAFETY: handle из нашего dlopen, запись уже снята.
            let rc = unsafe { dlclose(handle) };
            if rc != 0 {
                self.note_os_error();
            }
        }
    }

    /// `PE_FindExportedFunction` по живому образу из storage: реальный
    /// разбор экспортов (`pe_export_lookup`). Forwarder (`Module.Func`)
    /// здесь возвращает 0: резолв требует `MODULE_FindModule` /
    /// `ModuleLoader`, которого у бэкенда нет (шов; при заполненном
    /// `image` форвардер резолвит `ModuleLoader::pe_export_by_image`).
    fn pe_find_exported_function(
        &mut self,
        wm: &WineModref,
        func: &ProcAddressArg<'_>,
        _snoop: bool,
    ) -> Farproc {
        let bytes = match self.pe_bytes(wm) {
            Some(b) => b,
            None => return 0,
        };
        match pe_export_lookup(bytes, func) {
            Ok(PeExportResolved::Function { rva, .. }) => {
                wm.module.wrapping_add(rva as usize)
            }
            Ok(PeExportResolved::Forward { .. }) => 0,
            Err(_) => 0,
        }
    }

    /// `PE_FindNearFunctionName` по живому образу из storage: RVA =
    /// `addr - wm.module` (как в image-ветке `ModuleLoader`), дальше —
    /// дословная логика C в `pe_find_near_function_name`.
    fn pe_find_near_function_name(
        &mut self,
        wm: &WineModref,
        addr: Farproc,
    ) -> Option<String> {
        let bytes = self.pe_bytes(wm)?;
        pe_find_near_function_name(bytes, addr.wrapping_sub(wm.module) as u32)
    }

    /// `PE_InitDLL` (pe_image.c:1048) — ШОВ, не исполнение: предусловие C
    /// воспроизведено (только `IMAGE_FILE_DLL` + ненулевой
    /// `AddressOfEntryPoint` требуют вызова entrypoint'а; иначе TRUE;
    /// байт образа нет — FALSE, в C это был бы разыменователь по `module`).
    /// Сам вызов `entry(module, type, reserved)` НЕ делается: PE32-код
    /// нельзя исполнить в Linux-процессе (нет посекционного layout,
    /// релоков и Win32-окружения; transmute в файл-mmap даст исполнение
    /// байт по неверным смещениям). Встретив entrypoint, возвращаем FALSE
    /// (на ATTACH `ModuleLoader` превратит это в `ERROR_DLL_INIT_FAILED`,
    /// на DETACH результат игнорируется) и считаем случай в
    /// `unsupported_dll_main_calls`.
    fn pe_init_dll(&mut self, wm: &mut WineModref, _ty: u32, _reserved: Lpvoid) -> bool {
        let needs_entry_call = {
            let bytes = match self.pe_bytes(wm) {
                Some(b) => b,
                None => return false,
            };
            // Поля из заголовков тем же bounds-checked парсером, что и выше:
            // характеристики — COFF+18, AddressOfEntryPoint — opt+16.
            let parsed = (|| -> Option<bool> {
                if bytes.len() < 64 || &bytes[0..2] != b"MZ" {
                    return None;
                }
                let nt = rd_u32(bytes, 0x3c).ok()? as usize;
                let coff = nt + 4;
                let characteristics = rd_u16(bytes, coff + 18).ok()?;
                let entry_rva = rd_u32(bytes, coff + 20 + 16).ok()?;
                Some(characteristics & LF_IMAGE_FILE_DLL != 0 && entry_rva != 0)
            })();
            match parsed {
                Some(v) => v,
                None => return false,
            }
        };
        if needs_entry_call {
            self.dll_main_unsupported_calls += 1;
            false
        } else {
            true
        }
    }

    /// `dlsym` по dlopen-хэндлу из storage (ключ — `wm.module`). Хэндлов
    /// вне storage НЕ используется (после `dlclose` указатель висячий —
    /// в C modref при этом уже освобождён). Протокол `dlerror`: очистить
    /// до, при NULL-результате прочитать; легитимный NULL-символ без
    /// ошибки тоже даёт 0.
    fn elf_dlsym(&mut self, wm: &WineModref, name: &str) -> Farproc {
        use std::ffi::CString;
        let handle = match self.dl_handles.get(&wm.module) {
            Some(&h) => h,
            None => return 0,
        };
        let cname = match CString::new(name) {
            Ok(c) => c,
            Err(_) => return 0,
        };
        // SAFETY: handle жив в storage; строка имени валидна на вызов.
        unsafe {
            let _ = dlerror();
        }
        let sym = unsafe { dlsym(handle, cname.as_ptr()) };
        if sym.is_null() {
            let err = unsafe { dlerror() };
            if !err.is_null() {
                self.last_dl_error = Some(
                    unsafe { std::ffi::CStr::from_ptr(err) }
                        .to_string_lossy()
                        .into_owned(),
                );
            }
            return 0;
        }
        self.last_dl_error = None;
        sym as usize
    }

    /// `my_garbagecollection` (win32.c:6610) в пределах этого бэкенда:
    /// реестр/аллокатор/TLS из `win32.c` в крейте отсутствуют, поэтому GC
    /// выгружает всё оставшееся в storage (осиротевшие записи после
    /// `FreeLibrary` при опустевшем списке — ровно момент вызова в C),
    /// сбрасывает dlerror-состояние и считает вызовы.
    fn garbage_collection(&mut self) {
        self.gc_calls += 1;
        let modules: Vec<Hmodule> = self.pe_images.keys().copied().collect();
        for m in modules {
            self.release_pe(m);
        }
        let handles: Vec<Hmodule> = self.dl_handles.keys().copied().collect();
        for m in handles {
            if let Some(handle) = self.dl_handles.remove(&m) {
                // SAFETY: handle из нашего dlopen, запись уже снята.
                let rc = unsafe { dlclose(handle) };
                if rc != 0 {
                    self.note_os_error();
                }
            }
        }
        self.last_dl_error = None;
    }
}

// ---------------------------------------------------------------------------
// ModuleLoader — глобальное состояние module.c (local_wm, SegptrHeap,
// WIN32_LastError)
// ---------------------------------------------------------------------------

/// Состояние, которое в C — file-scope глобалы:
/// `modref_list* local_wm`, `HANDLE SegptrHeap`, `WIN32_LastError`.
/// Порядок `mods`: от старых к новым; голова списка `local_wm` = последний
/// элемент (C ходит от головы по `prev`, здесь — `iter().rev()`).
#[derive(Clone, Debug)]
pub struct ModuleLoader {
    pub mods: Vec<WineModref>,
    /// `SegptrHeap` (module.c:55) — в самом файле только объявлен.
    pub segptr_heap: Handle,
    pub last_error: u32,
    /// ELF-ветки в C отгорожены `#ifdef HAVE_LIBDL`, а на строке 35 файла
    /// стоит `#undef HAVE_LIBDL`: в этой сборке ELF-fallback мёртв и
    /// `MODULE_GetProcAddress` для ELF падает в `default`. Флаг по умолчанию
    /// `false` повторяет это; `true` включает вызовы dlopen-стабов трейта.
    pub elf_fallback: bool,
}
impl Default for ModuleLoader {
    fn default() -> Self {
        ModuleLoader {
            mods: Vec::new(),
            segptr_heap: 0,
            last_error: 0,
            elf_fallback: false,
        }
    }
}

impl ModuleLoader {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_last_error(&mut self, e: u32) {
        self.last_error = e;
    }
    pub fn get_last_error(&self) -> u32 {
        self.last_error
    }
    pub fn is_empty(&self) -> bool {
        self.mods.is_empty()
    }
    pub fn len(&self) -> usize {
        self.mods.len()
    }

    /// `MODULE_FindModule(m)`: от головы списка, первое имя файла, в которое
    /// `m` входит как подстрока (`strstr`). Пустая подстрока матчит голову.
    pub fn find_module_idx(&self, needle: &str) -> Option<usize> {
        self.mods
            .iter()
            .rposition(|wm| wm.filename.contains(needle))
    }
    pub fn find_module(&self, needle: &str) -> Option<&WineModref> {
        self.find_module_idx(needle).map(|i| &self.mods[i])
    }

    /// `MODULE32_LookupHMODULE(m)`: от головы, совпадение `wm->module`.
    pub fn lookup_hmodule_idx(&self, m: Hmodule) -> Option<usize> {
        self.mods.iter().rposition(|wm| wm.module == m)
    }
    pub fn lookup_hmodule(&self, m: Hmodule) -> Option<&WineModref> {
        self.lookup_hmodule_idx(m).map(|i| &self.mods[i])
    }

    /// `MODULE_RemoveFromList(mod)` по индексу узла списка.
    /// Quirk оригинала сохранён: одноэлементный список очищается безусловно
    /// (в C проверка `prev==NULL && next==NULL` стоит до сверки указателя).
    pub fn remove_from_list(&mut self, idx: usize) -> bool {
        if self.mods.is_empty() || idx >= self.mods.len() {
            return false;
        }
        if self.mods.len() == 1 {
            self.mods.clear();
            return true;
        }
        self.mods.remove(idx);
        true
    }
    /// То же по хэндлу: одноэлементный список сносится даже при чужом хэндле
    /// (точный повтор C-поведения с указателем).
    pub fn remove_from_list_by_handle(&mut self, m: Hmodule) -> bool {
        if self.mods.is_empty() {
            return false;
        }
        if self.mods.len() == 1 {
            self.mods.clear();
            return true;
        }
        match self.lookup_hmodule_idx(m) {
            Some(i) => {
                self.mods.remove(i);
                true
            }
            None => false,
        }
    }

    /// `MODULE_FindNearFunctionName(f)` — идёт от головы, возвращает имя
    /// ПЕРВОГО модуля, для которого `PE_FindNearFunctionName` дал результат.
    /// NB: в C результат ошибочно кастится обратно в `WINE_MODREF*`
    /// (`return (WINE_MODREF*)s;` — возвращается указатель на строку-имя);
    /// здесь возвращаем само имя, баг не воспроизводим по соображениям
    /// безопасности (см. SUMMARY/NEEDS).
    pub fn find_near_function_name(
        &mut self,
        f: Farproc,
        backend: &mut dyn ModuleBackend,
    ) -> Option<String> {
        for idx in (0..self.mods.len()).rev() {
            let s = {
                let wm = &self.mods[idx];
                if wm.module_type == MODULE32_PE && !wm.image.is_empty() {
                    // RVA = addr - base (C: funcAddr - load_addr), усечение к u32.
                    pe_find_near_function_name(&wm.image, f.wrapping_sub(wm.module) as u32)
                } else {
                    // В C для не-PE и без-имаджа всё равно зовётся PE-вариант.
                    backend.pe_find_near_function_name(wm, f)
                }
            };
            if s.is_some() {
                return s;
            }
        }
        None
    }

    /// `MODULE_InitDll(wm, type, lpReserved)` для модуля по индексу.
    /// Пропускает модули с `DONT_RESOLVE_REFS`/`LOAD_AS_DATAFILE` (→TRUE),
    /// PE делегирует бэкенду, ELF — no-op (dlopen уже всё сделал), иначе FALSE.
    pub fn module_init_dll(
        &mut self,
        idx: usize,
        backend: &mut dyn ModuleBackend,
        ty: u32,
        reserved: Lpvoid,
    ) -> bool {
        let (skip, mtype) = {
            let wm = &self.mods[idx];
            (
                wm.flags & (WINE_MODREF_DONT_RESOLVE_REFS | WINE_MODREF_LOAD_AS_DATAFILE) != 0,
                wm.module_type,
            )
        };
        if skip {
            return true;
        }
        match mtype {
            MODULE32_PE => backend.pe_init_dll(&mut self.mods[idx], ty, reserved),
            MODULE32_ELF => true,
            _ => false,
        }
    }

    /// Внутреннее тело `MODULE_DllProcessAttach`: вставляет `wm` в список
    /// ДО вызова init (как в C), возвращает (результат, индекс в списке).
    /// `None`-индекс — ранний выход по `MARKER|PROCESS_ATTACHED`: в C модуль
    /// при этом не вставляется повторно и возвращается TRUE.
    /// Рекурсия по deps в C закомментирована — здесь тоже не выполняется.
    fn attach_owned(
        &mut self,
        mut wm: WineModref,
        backend: &mut dyn ModuleBackend,
        reserved: Lpvoid,
    ) -> (bool, Option<usize>) {
        if wm.flags & (WINE_MODREF_MARKER | WINE_MODREF_PROCESS_ATTACHED) != 0 {
            return (true, None);
        }
        wm.flags |= WINE_MODREF_MARKER;
        self.mods.push(wm);
        let idx = self.mods.len() - 1;
        self.mods[idx].flags &= !WINE_MODREF_MARKER;
        // retv в C на этой точке всегда TRUE (цикл по deps отключён).
        let retv = self.module_init_dll(idx, backend, DLL_PROCESS_ATTACH, reserved);
        if retv {
            self.mods[idx].flags |= WINE_MODREF_PROCESS_ATTACHED;
        }
        (retv, Some(idx))
    }

    /// `MODULE_DllProcessAttach(wm, lpReserved)` (см. `attach_owned`).
    /// Владение: в C `wm` — указатель на уже существующий объект; здесь
    /// при раннем выходе `wm` поглощается и не вставляется (см. NEEDS).
    pub fn dll_process_attach(
        &mut self,
        wm: WineModref,
        backend: &mut dyn ModuleBackend,
        reserved: Lpvoid,
    ) -> bool {
        self.attach_owned(wm, backend, reserved).0
    }

    /// `MODULE_DllProcessDetach(wm, bForceDetach, lpReserved)`.
    /// `bForceDetach` в C не используется (тело закомментировано) — параметр
    /// сохранён для сигнатурной верности, игнорируется.
    pub fn dll_process_detach(
        &mut self,
        idx: usize,
        _b_force_detach: bool,
        backend: &mut dyn ModuleBackend,
        reserved: Lpvoid,
    ) {
        self.mods[idx].flags &= !WINE_MODREF_PROCESS_ATTACHED;
        let _ = self.module_init_dll(idx, backend, DLL_PROCESS_DETACH, reserved);
    }

    /// Внутренний `MODULE_LoadLibraryExA(libname, hfile, flags)`:
    /// сохраняет last-error, ставит `ERROR_FILE_NOT_FOUND`, пробует PE,
    /// затем (только при `elf_fallback`) ELF; при успехе bump-ит refCount
    /// и восстанавливает last-error. `hfile` в C не используется.
    pub fn module_load_library_ex_a(
        &mut self,
        path: &str,
        _hfile: Hfile,
        flags: Dword,
        backend: &mut dyn ModuleBackend,
    ) -> Option<WineModref> {
        let err = self.last_error;
        self.last_error = ERROR_FILE_NOT_FOUND;
        let mut pwm = backend.pe_load_library_ex_a(path, flags);
        if pwm.is_none() && self.elf_fallback {
            pwm = backend.elf_load_library_ex_a(path, flags);
        }
        match pwm {
            Some(mut m) => {
                m.ref_count += 1;
                self.last_error = err;
                Some(m)
            }
            None => None,
        }
    }

    /// Внутренний `MODULE_FreeLibrary(wm)`: detach + `PE_UnloadLibrary`,
    /// всегда TRUE. PE-выгрузка зовётся и для ELF (как в C).
    pub fn module_free_library_at(&mut self, idx: usize, backend: &mut dyn ModuleBackend) -> bool {
        self.dll_process_detach(idx, false, backend, 0);
        backend.pe_unload_library(&self.mods[idx]);
        true
    }

    /// Публичный `LoadLibraryExA(libname, hfile, flags)`.
    /// Кандидаты в пути строит [`load_library_candidate_paths`] (та же
    /// арифметика индекса `i`, что в C); при провале attach — free +
    /// `ERROR_DLL_INIT_FAILED` + удаление из списка.
    /// Отключённый `#if 0`-блок патчей кодеков (module.c:441-596) не портирован.
    pub fn load_library_ex_a(
        &mut self,
        libname: Option<&str>,
        hfile: Handle,
        flags: Dword,
        backend: &mut dyn ModuleBackend,
    ) -> Hmodule {
        let libname = match libname {
            None => {
                self.last_error = ERROR_INVALID_PARAMETER;
                return 0;
            }
            Some(n) => n,
        };
        if let Some(wm) = self.find_module(libname) {
            return wm.module;
        }
        let mut checked = String::new(); // буфер 2000 в C; дальше только #if 0
        let mut loaded: Option<WineModref> = None;
        for cand in load_library_candidate_paths(libname) {
            match self.module_load_library_ex_a(&cand, hfile as Hfile, flags, backend) {
                Some(w) => {
                    loaded = Some(w);
                    break;
                }
                None => {
                    if !checked.is_empty() {
                        checked.push_str(", ");
                    }
                    checked.push_str(&cand);
                    checked = trunc_string(checked, 1500); // checked[1500]=0
                }
            }
        }
        let _ = &checked; // в C используется лишь мёртвым #if 0 кодом
        if let Some(w) = loaded {
            let handle = w.module;
            let (ok, idx_opt) = self.attach_owned(w, backend, 0);
            if !ok {
                if let Some(idx) = idx_opt {
                    let _ = self.module_free_library_at(idx, backend);
                }
                self.last_error = ERROR_DLL_INIT_FAILED;
                if let Some(idx) = idx_opt {
                    self.remove_from_list(idx);
                }
                return 0;
            }
            return handle;
        }
        0
    }

    /// `LoadLibraryA(libname)`.
    pub fn load_library_a(
        &mut self,
        libname: Option<&str>,
        backend: &mut dyn ModuleBackend,
    ) -> Hmodule {
        self.load_library_ex_a(libname, 0, 0, backend)
    }

    /// Публичный `FreeLibrary(hLibModule)`: lookup → free → remove из списка;
    /// если список опустел — `my_garbagecollection()` (стаб бэкенда).
    pub fn free_library(
        &mut self,
        h_lib_module: Hmodule,
        backend: &mut dyn ModuleBackend,
    ) -> WinBool {
        let idx = self.lookup_hmodule_idx(h_lib_module);
        if idx.is_none() || h_lib_module == 0 {
            self.last_error = ERROR_INVALID_HANDLE;
            return FALSE;
        }
        let idx = idx.unwrap();
        let retv = self.module_free_library_at(idx, backend);
        self.remove_from_list(idx);
        if self.mods.is_empty() {
            backend.garbage_collection();
        }
        if retv {
            TRUE
        } else {
            FALSE
        }
    }

    /// `GetProcAddress(hModule, function)` = `MODULE_GetProcAddress(..., TRUE)`.
    pub fn get_proc_address(
        &mut self,
        h_module: Hmodule,
        function: ProcAddressArg<'_>,
        backend: &mut dyn ModuleBackend,
    ) -> Farproc {
        self.module_get_proc_address(h_module, function, true, backend)
    }

    /// `MODULE_GetProcAddress(hModule, function, snoop)`.
    /// PE с заполненным `image` разрешается реальным парсером экспортов
    /// (включая forwarder-цепочки через `find_module` — как в
    /// `PE_FindExportedFunction`), без имаджа — стабом бэкенда.
    /// ELF — только при `elf_fallback` (в сборке C это `#undef HAVE_LIBDL`
    /// → ветка мертва, ELF уходит в `default` с `ERROR_INVALID_HANDLE`).
    pub fn module_get_proc_address(
        &mut self,
        h_module: Hmodule,
        function: ProcAddressArg<'_>,
        snoop: bool,
        backend: &mut dyn ModuleBackend,
    ) -> Farproc {
        let idx = match self.lookup_hmodule_idx(h_module) {
            Some(i) => i,
            None => {
                self.last_error = ERROR_INVALID_HANDLE;
                return 0;
            }
        };
        let mtype = self.mods[idx].module_type;
        match mtype {
            MODULE32_PE => {
                let proc = if !self.mods[idx].image.is_empty() {
                    self.pe_export_by_image(idx, &function, snoop, backend)
                } else {
                    backend.pe_find_exported_function(&self.mods[idx], &function, snoop)
                };
                if proc == 0 {
                    self.last_error = ERROR_PROC_NOT_FOUND;
                }
                proc
            }
            MODULE32_ELF if self.elf_fallback => {
                let name = function.name().unwrap_or("");
                let proc = backend.elf_dlsym(&self.mods[idx], name);
                if proc == 0 {
                    self.last_error = ERROR_PROC_NOT_FOUND;
                }
                proc
            }
            _ => {
                self.last_error = ERROR_INVALID_HANDLE;
                0
            }
        }
    }

    /// Экспорт по байтовому образу (не `pe_image.c`, а его логика из
    /// `PE_FindExportedFunction`): forwarder `Module.Func` рекурсивно
    /// резолвится через `MODULE_FindModule` + `MODULE_GetProcAddress`.
    fn pe_export_by_image(
        &mut self,
        idx: usize,
        function: &ProcAddressArg<'_>,
        snoop: bool,
        backend: &mut dyn ModuleBackend,
    ) -> Farproc {
        let parsed = pe_export_lookup(&self.mods[idx].image, function);
        let base = self.mods[idx].module;
        match parsed {
            Ok(PeExportResolved::Function { rva, .. }) => base.wrapping_add(rva as usize),
            Ok(PeExportResolved::Forward { module, func, .. }) => {
                match self.find_module_idx(&module) {
                    Some(tidx) => {
                        let h = self.mods[tidx].module;
                        self.module_get_proc_address(
                            h,
                            ProcAddressArg::Name(&func),
                            snoop,
                            backend,
                        )
                    }
                    None => 0,
                }
            }
            Err(_) => 0,
        }
    }
}

/// Кандидаты-пути из `LoadLibraryExA` (module.c:375-429) — чистая функция.
/// `listpath = {"", "", NULL}`; индекс `i` стартует с -1 и инкрементится
/// в условии цикла; относительное имя (`*libname != '/'`) делает `i++`
/// до цикла. Следствия, сохранённые точно:
/// * относительное имя: попытка `i=0` («просто имя») пропускается,
///   единственный кандидат — `"./" + "/" + name[..100]` = `.//name`;
/// * абсолютное имя: кандидаты `name[..511]`, затем `.///abs/name[..100]`;
/// * каждый кандидат обрезан до 511 байт (`path[511]=0`).
pub fn load_library_candidate_paths(libname: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut i: i32 = -1;
    if !libname.starts_with('/') {
        i += 1;
    }
    // listpath[0], listpath[1] непусты (""), listpath[2] == NULL — терминатор.
    loop {
        i += 1;
        if i >= 2 {
            break;
        }
        let mut path: String = if i == 0 {
            trunc_str(libname, 511).to_string() // strncpy(path, libname, 511)
        } else {
            "./".to_string() // strncpy(path, "./", 300)
        };
        if i > 0 {
            path.push('/');
            path.push_str(trunc_str(libname, 100)); // strncat(path, libname, 100)
        }
        out.push(trunc_string(path, 511));
    }
    out
}

/// Усечение по байтам как `strncpy(...,N)`, но без разрезания UTF-8
/// (для ASCII-путей, каковые здесь, разницы нет).
fn trunc_str(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}
fn trunc_string(s: String, max: usize) -> String {
    if s.len() <= max {
        s
    } else {
        trunc_str(&s, max).to_string()
    }
}

// ---------------------------------------------------------------------------
// PE-парсинг на байтовых срезах (логика pe_image.c вокруг вызовов из module.c)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    Truncated { offset: usize, need: usize, len: usize },
    BadMz,
    BadPeSignature,
    BadElfMagic,
    UnsupportedElfClass(u8),
    UnsupportedElfData(u8),
    UnsupportedPeMagic(u16),
    NoExportDirectory,
    InvalidRva(u32),
    InvalidString { offset: usize },
    NameNotFound,
    OrdinalOutOfRange,
    /// Функция по ordinal есть, но её RVA = 0 (C возвращает NULL).
    EmptyFunction,
    ForwarderNoDot,
    /// Модуль forwarder'а длиннее буфера C `char module[256]`.
    ForwarderModuleTooLong { len: usize },
}
impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self)
    }
}
impl std::error::Error for ParseError {}

fn rd_u16(b: &[u8], off: usize) -> Result<u16, ParseError> {
    let s = b
        .get(off..off + 2)
        .ok_or(ParseError::Truncated { offset: off, need: 2, len: b.len() })?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}
fn rd_u32(b: &[u8], off: usize) -> Result<u32, ParseError> {
    let s = b
        .get(off..off + 4)
        .ok_or(ParseError::Truncated { offset: off, need: 4, len: b.len() })?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}
fn rd_u64(b: &[u8], off: usize) -> Result<u64, ParseError> {
    let s = b
        .get(off..off + 8)
        .ok_or(ParseError::Truncated { offset: off, need: 8, len: b.len() })?;
    Ok(u64::from_le_bytes([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
    ]))
}
fn rd_u16_e(b: &[u8], off: usize, little: bool) -> Result<u16, ParseError> {
    let v = rd_u16(b, off)?;
    Ok(if little { v } else { v.swap_bytes() })
}
fn rd_u32_e(b: &[u8], off: usize, little: bool) -> Result<u32, ParseError> {
    let v = rd_u32(b, off)?;
    Ok(if little { v } else { v.swap_bytes() })
}
fn rd_u64_e(b: &[u8], off: usize, little: bool) -> Result<u64, ParseError> {
    let v = rd_u64(b, off)?;
    Ok(if little { v } else { v.swap_bytes() })
}
fn rd_cstr(b: &[u8], off: usize) -> Result<String, ParseError> {
    let slice = b
        .get(off..)
        .ok_or(ParseError::InvalidString { offset: off })?;
    let end = slice
        .iter()
        .position(|&c| c == 0)
        .ok_or(ParseError::InvalidString { offset: off })?;
    Ok(String::from_utf8_lossy(&slice[..end]).into_owned())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageKind {
    Pe,
    Elf,
    Unknown,
}

/// Тип образа по сигнатурам: ELF-magic либо MZ + проверяемая `"PE\0\0"`.
pub fn identify_image(b: &[u8]) -> ImageKind {
    if b.len() >= 4 && b[0] == 0x7f && &b[1..4] == b"ELF" {
        return ImageKind::Elf;
    }
    if b.len() >= 64 && &b[0..2] == b"MZ" {
        if let Ok(off) = rd_u32(b, 0x3c) {
            let off = off as usize;
            if b.get(off..off + 4) == Some(b"PE\0\0".as_slice()) {
                return ImageKind::Pe;
            }
        }
    }
    ImageKind::Unknown
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeSection {
    pub name: String,
    pub virtual_size: u32,
    pub virtual_address: u32,
    pub raw_size: u32,
    pub raw_ptr: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeInfo {
    pub is64: bool,
    pub machine: u16,
    pub num_sections: u16,
    pub image_base: u64,
    pub size_of_headers: u32,
    pub export_rva: u32,
    pub export_size: u32,
    pub sections: Vec<PeSection>,
}

/// DOS `e_lfanew` → NT-заголовок → COFF + optional (PE32/PE32+) +
/// export data-directory + таблица секций. Все чтения bounds-checked.
pub fn parse_pe_header(b: &[u8]) -> Result<PeInfo, ParseError> {
    if b.len() < 64 {
        return Err(ParseError::Truncated { offset: 0, need: 64, len: b.len() });
    }
    if &b[0..2] != b"MZ" {
        return Err(ParseError::BadMz);
    }
    let nt = rd_u32(b, 0x3c)? as usize;
    if b.get(nt..nt + 4) != Some(b"PE\0\0".as_slice()) {
        return Err(ParseError::BadPeSignature);
    }
    let coff = nt + 4;
    let machine = rd_u16(b, coff)?;
    let num_sections = rd_u16(b, coff + 2)?;
    let size_opt = rd_u16(b, coff + 16)? as usize;
    let opt = coff + 20;
    let magic = rd_u16(b, opt)?;
    let (is64, image_base, dd_base) = match magic {
        0x10b => (false, rd_u32(b, opt + 28)? as u64, opt + 96),
        0x20b => (true, rd_u64(b, opt + 24)?, opt + 112),
        m => return Err(ParseError::UnsupportedPeMagic(m)),
    };
    let size_of_headers = rd_u32(b, opt + 60)?;
    let export_rva = rd_u32(b, dd_base)?;
    let export_size = rd_u32(b, dd_base + 4)?;
    let sec_off = opt + size_opt;
    let mut sections = Vec::new();
    for i in 0..num_sections as usize {
        let off = sec_off + i * 40;
        let raw_name = b
            .get(off..off + 8)
            .ok_or(ParseError::Truncated { offset: off, need: 8, len: b.len() })?;
        let nul = raw_name.iter().position(|&c| c == 0).unwrap_or(8);
        sections.push(PeSection {
            name: String::from_utf8_lossy(&raw_name[..nul]).into_owned(),
            virtual_size: rd_u32(b, off + 8)?,
            virtual_address: rd_u32(b, off + 12)?,
            raw_size: rd_u32(b, off + 16)?,
            raw_ptr: rd_u32(b, off + 20)?,
        });
    }
    Ok(PeInfo {
        is64,
        machine,
        num_sections,
        image_base,
        size_of_headers,
        export_rva,
        export_size,
        sections,
    })
}

/// RVA → смещение в файловом образе: хидеры маппятся 1:1 ниже
/// `SizeOfHeaders`, дальше — по секциям (учитывая raw-size для хвоста в BSS).
pub fn pe_rva_to_offset(info: &PeInfo, rva: u32) -> Option<usize> {
    if rva < info.size_of_headers {
        return Some(rva as usize);
    }
    for s in &info.sections {
        let span = s.virtual_size.max(s.raw_size);
        if rva >= s.virtual_address && rva - s.virtual_address < span {
            let delta = rva - s.virtual_address;
            if delta < s.raw_size {
                return Some((s.raw_ptr + delta) as usize);
            }
            return None; // BSS: в файловом образе байт нет
        }
    }
    None
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeNamedExport {
    pub name: String,
    /// Индекс в `AddressOfFunctions` (значение из `AddressOfNameOrdinals`).
    pub ordinal: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeExports {
    pub info: PeInfo,
    pub base: u32,
    pub num_functions: u32,
    pub num_names: u32,
    /// RVA по ordinal-индексу (0 = пустой слот).
    pub functions: Vec<u32>,
    /// Имена в порядке таблицы `AddressOfNames`.
    pub named: Vec<PeNamedExport>,
}

/// `IMAGE_EXPORT_DIRECTORY` + таблицы функций/имён/ordinals на байтах.
pub fn parse_pe_exports(b: &[u8]) -> Result<PeExports, ParseError> {
    let info = parse_pe_header(b)?;
    if info.export_rva == 0 {
        return Err(ParseError::NoExportDirectory);
    }
    let dir = pe_rva_to_offset(&info, info.export_rva)
        .ok_or(ParseError::InvalidRva(info.export_rva))?;
    let base = rd_u32(b, dir + 16)?;
    let num_functions = rd_u32(b, dir + 20)?;
    let num_names = rd_u32(b, dir + 24)?;
    let addr_funcs = rd_u32(b, dir + 28)?;
    let addr_names = rd_u32(b, dir + 32)?;
    let addr_ords = rd_u32(b, dir + 36)?;

    let mut functions = Vec::new();
    for i in 0..num_functions {
        let rva = addr_funcs
            .checked_add(i.checked_mul(4).ok_or(ParseError::InvalidRva(addr_funcs))?)
            .ok_or(ParseError::InvalidRva(addr_funcs))?;
        let off = pe_rva_to_offset(&info, rva).ok_or(ParseError::InvalidRva(rva))?;
        functions.push(rd_u32(b, off)?);
    }
    let mut named = Vec::new();
    for i in 0..num_names {
        let name_ptr_rva = addr_names
            .checked_add(i.checked_mul(4).ok_or(ParseError::InvalidRva(addr_names))?)
            .ok_or(ParseError::InvalidRva(addr_names))?;
        let p_off =
            pe_rva_to_offset(&info, name_ptr_rva).ok_or(ParseError::InvalidRva(name_ptr_rva))?;
        let name_rva = rd_u32(b, p_off)?;
        let ord_ptr_rva = addr_ords
            .checked_add(i.checked_mul(2).ok_or(ParseError::InvalidRva(addr_ords))?)
            .ok_or(ParseError::InvalidRva(addr_ords))?;
        let o_off =
            pe_rva_to_offset(&info, ord_ptr_rva).ok_or(ParseError::InvalidRva(ord_ptr_rva))?;
        let ordinal = rd_u16(b, o_off)?;
        let n_off = pe_rva_to_offset(&info, name_rva).ok_or(ParseError::InvalidRva(name_rva))?;
        named.push(PeNamedExport {
            name: rd_cstr(b, n_off)?,
            ordinal,
        });
    }
    Ok(PeExports {
        info,
        base,
        num_functions,
        num_names,
        functions,
        named,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PeExportResolved {
    Function {
        rva: u32,
        /// Индекс в таблице функций.
        ordinal: u32,
        name: Option<String>,
    },
    /// RVA попал внутрь export-директории → строка вида `Module.Func`
    /// (разрезана по первому `.`, как в pe_image.c).
    Forward {
        module: String,
        func: String,
        name: Option<String>,
    },
}

/// Логика `PE_FindExportedFunction` (pe_image.c:131-249) на срезе байт:
/// имя — бинарный поиск по именам + линейный fallback (как в C), ordinal —
/// `ord - Base`; диапазон `ordinal >= NumberOfFunctions` и RVA=0 — ошибки;
/// адрес внутри export-директории — forwarder.
pub fn pe_export_lookup(
    image: &[u8],
    func: &ProcAddressArg<'_>,
) -> Result<PeExportResolved, ParseError> {
    let exports = parse_pe_exports(image)?;
    let (ordinal_idx, ename): (u32, Option<String>) = match func {
        ProcAddressArg::Name(want) => {
            // C: binary search, затем линейный проход с ERR при попадании.
            let hit = exports
                .named
                .binary_search_by(|e| e.name.as_str().cmp(want))
                .ok()
                .or_else(|| {
                    exports.named.iter().position(|e| e.name == *want)
                });
            match hit {
                Some(pos) => (
                    exports.named[pos].ordinal as u32,
                    Some(exports.named[pos].name.clone()),
                ),
                None => return Err(ParseError::NameNotFound),
            }
        }
        ProcAddressArg::Ordinal(ord) => {
            let idx = (*ord as u32)
                .checked_sub(exports.base)
                .ok_or(ParseError::OrdinalOutOfRange)?;
            // snoop-only поиск имени в C; informational, на результат не влияет.
            let name = exports
                .named
                .iter()
                .find(|e| e.ordinal as u32 == idx)
                .map(|e| e.name.clone());
            (idx, name)
        }
    };
    if ordinal_idx >= exports.num_functions {
        return Err(ParseError::OrdinalOutOfRange);
    }
    let addr = *exports
        .functions
        .get(ordinal_idx as usize)
        .ok_or(ParseError::OrdinalOutOfRange)?;
    if addr == 0 {
        return Err(ParseError::EmptyFunction);
    }
    let range_start = exports.info.export_rva;
    let range_end = range_start.wrapping_add(exports.info.export_size);
    if addr >= range_start && addr < range_end {
        let off = pe_rva_to_offset(&exports.info, addr).ok_or(ParseError::InvalidRva(addr))?;
        let forward = rd_cstr(image, off)?;
        let dot = forward.find('.').ok_or(ParseError::ForwarderNoDot)?;
        if dot >= 256 {
            return Err(ParseError::ForwarderModuleTooLong { len: dot });
        }
        Ok(PeExportResolved::Forward {
            module: forward[..dot].to_string(),
            func: forward[dot + 1..].to_string(),
            name: ename,
        })
    } else {
        Ok(PeExportResolved::Function {
            rva: addr,
            ordinal: ordinal_idx,
            name: ename,
        })
    }
}

/// `PE_FindFunctionName` по срезу: имя, чей `load_base + func_rva == addr`
/// (здесь — равенство RVA).
pub fn pe_find_function_name(image: &[u8], addr_rva: u32) -> Option<String> {
    let exports = parse_pe_exports(image).ok()?;
    for e in &exports.named {
        if exports.functions.get(e.ordinal as usize) == Some(&addr_rva) {
            return Some(e.name.clone());
        }
    }
    None
}

/// `PE_FindNearFunctionName` по срезу — условие C перенесено один-в-един:
/// первое `j`, где `prev_func_rva >= target && func[j] < target`, даёт
/// `name[j-1]`. При `j == 0` в C читается `name[-1]` (UB); здесь — `None`.
pub fn pe_find_near_function_name(image: &[u8], addr_rva: u32) -> Option<String> {
    let exports = parse_pe_exports(image).ok()?;
    let mut last_func: u32 = 0;
    for (j, e) in exports.named.iter().enumerate() {
        let f = match exports.functions.get(e.ordinal as usize) {
            Some(&v) => v,
            None => continue,
        };
        if last_func >= addr_rva && f < addr_rva {
            if j == 0 {
                return None; // C: name[-1] — UB, в Rust не воспроизводим
            }
            return Some(exports.named[j - 1].name.clone());
        }
        last_func = f;
    }
    None
}

// ---------------------------------------------------------------------------
// ELF-парсинг на байтовых срезах (аналог dlsym-поиска по файлу; сам dlopen —
// за трейтом ModuleBackend)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElfInfo {
    pub is64: bool,
    pub little_endian: bool,
    pub elf_type: u16,
    pub machine: u16,
    pub entry: u64,
    pub phoff: u64,
    pub shoff: u64,
    pub phnum: u16,
    /// Разрешённое число секций (extended numbering через sh_size секции 0).
    pub shnum: usize,
    pub shentsize: u16,
}

/// ELF32/ELF64 заголовок, оба порядка байт. Extended `e_shnum==0` читается
/// из `sh_size` секции 0 (только если есть секции).
pub fn parse_elf_header(b: &[u8]) -> Result<ElfInfo, ParseError> {
    if b.len() < 16 || !(b[0] == 0x7f && &b[1..4] == b"ELF") {
        return Err(ParseError::BadElfMagic);
    }
    let is64 = match b[4] {
        1 => false,
        2 => true,
        c => return Err(ParseError::UnsupportedElfClass(c)),
    };
    let little = match b[5] {
        1 => true,
        2 => false,
        d => return Err(ParseError::UnsupportedElfData(d)),
    };
    let elf_type = rd_u16_e(b, 16, little)?;
    let machine = rd_u16_e(b, 18, little)?;
    let (entry, phoff, shoff, phnum, shentsize, shnum_raw) = if is64 {
        (
            rd_u64_e(b, 24, little)?,
            rd_u64_e(b, 32, little)?,
            rd_u64_e(b, 40, little)?,
            rd_u16_e(b, 56, little)?,
            rd_u16_e(b, 58, little)?,
            rd_u16_e(b, 60, little)? as usize,
        )
    } else {
        (
            rd_u32_e(b, 24, little)? as u64,
            rd_u32_e(b, 28, little)? as u64,
            rd_u32_e(b, 32, little)? as u64,
            rd_u16_e(b, 44, little)?,
            rd_u16_e(b, 46, little)?,
            rd_u16_e(b, 48, little)? as usize,
        )
    };
    let mut shnum = shnum_raw;
    if shnum == 0 && shoff != 0 {
        // e_shnum == 0 + настоящие секции: счёт в sh_size секции 0.
        let s0 = shoff as usize;
        let sz = if is64 {
            rd_u64_e(b, s0 + 32, little)?
        } else {
            rd_u32_e(b, s0 + 20, little)? as u64
        };
        shnum = sz as usize;
    }
    Ok(ElfInfo {
        is64,
        little_endian: little,
        elf_type,
        machine,
        entry,
        phoff,
        shoff,
        phnum,
        shnum,
        shentsize,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElfSection {
    pub name_offset: u32,
    pub typ: u32,
    pub flags: u64,
    pub addr: u64,
    pub offset: u64,
    pub size: u64,
    pub link: u32,
    pub info: u32,
    pub entsize: u64,
}

pub fn parse_elf_sections(b: &[u8], info: &ElfInfo) -> Result<Vec<ElfSection>, ParseError> {
    let mut out = Vec::new();
    let struct_size = if info.is64 { 64usize } else { 40usize };
    let entsize = if info.shentsize == 0 {
        struct_size
    } else {
        info.shentsize as usize
    };
    for i in 0..info.shnum {
        let off = info.shoff as usize + i * entsize;
        let sec = if info.is64 {
            ElfSection {
                name_offset: rd_u32_e(b, off, info.little_endian)?,
                typ: rd_u32_e(b, off + 4, info.little_endian)?,
                flags: rd_u64_e(b, off + 8, info.little_endian)?,
                addr: rd_u64_e(b, off + 16, info.little_endian)?,
                offset: rd_u64_e(b, off + 24, info.little_endian)?,
                size: rd_u64_e(b, off + 32, info.little_endian)?,
                link: rd_u32_e(b, off + 40, info.little_endian)?,
                info: rd_u32_e(b, off + 44, info.little_endian)?,
                entsize: rd_u64_e(b, off + 56, info.little_endian)?,
            }
        } else {
            ElfSection {
                name_offset: rd_u32_e(b, off, info.little_endian)?,
                typ: rd_u32_e(b, off + 4, info.little_endian)?,
                flags: rd_u32_e(b, off + 8, info.little_endian)? as u64,
                addr: rd_u32_e(b, off + 12, info.little_endian)? as u64,
                offset: rd_u32_e(b, off + 16, info.little_endian)? as u64,
                size: rd_u32_e(b, off + 20, info.little_endian)? as u64,
                link: rd_u32_e(b, off + 24, info.little_endian)?,
                info: rd_u32_e(b, off + 28, info.little_endian)?,
                entsize: rd_u32_e(b, off + 36, info.little_endian)? as u64,
            }
        };
        out.push(sec);
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElfSymbol {
    pub name: String,
    pub value: u64,
    pub size: u64,
    pub info: u8,
    /// `STT_*` = `info & 0xf`, `STB_*` = `info >> 4` (не распаковано).
    pub shndx: u16,
}

/// Все символы `.dynsym` (SHT_DYNSYM=11) с именами из связанной секции
/// строк (`sh_link`). Первый символ (пустой) включается как в таблице.
pub fn elf_dynsym_symbols(image: &[u8]) -> Result<Vec<ElfSymbol>, ParseError> {
    let info = parse_elf_header(image)?;
    let sections = parse_elf_sections(image, &info)?;
    let little = info.little_endian;
    let mut out = Vec::new();
    for sec in &sections {
        if sec.typ != 11 {
            continue; // не SHT_DYNSYM
        }
        let strtab = match sections.get(sec.link as usize) {
            Some(s) => s,
            None => continue,
        };
        let entsize = if sec.entsize != 0 {
            sec.entsize as usize
        } else if info.is64 {
            24
        } else {
            16
        };
        if entsize == 0 {
            continue;
        }
        let count = (sec.size as usize) / entsize;
        for i in 0..count {
            let off = sec.offset as usize + i * entsize;
            let (name_off, value, size, sinfo, shndx) = if info.is64 {
                (
                    rd_u32_e(image, off, little)?,
                    rd_u64_e(image, off + 8, little)?,
                    rd_u64_e(image, off + 16, little)?,
                    image
                        .get(off + 4)
                        .copied()
                        .ok_or(ParseError::Truncated { offset: off + 4, need: 1, len: image.len() })?,
                    rd_u16_e(image, off + 6, little)?,
                )
            } else {
                (
                    rd_u32_e(image, off, little)?,
                    rd_u32_e(image, off + 4, little)? as u64,
                    rd_u32_e(image, off + 8, little)? as u64,
                    image
                        .get(off + 12)
                        .copied()
                        .ok_or(ParseError::Truncated { offset: off + 12, need: 1, len: image.len() })?,
                    rd_u16_e(image, off + 14, little)?,
                )
            };
            let name_at = strtab.offset as usize + name_off as usize;
            let name = if name_off == 0 {
                String::new()
            } else {
                rd_cstr(image, name_at)?
            };
            out.push(ElfSymbol {
                name,
                value,
                size,
                info: sinfo,
                shndx,
            });
        }
    }
    Ok(out)
}

/// Поиск символа по имени в `.dynsym` файлового образа (не `dlsym` —
/// тот работает с живым dlopen-handle и остаётся за трейтом).
pub fn elf_find_symbol(image: &[u8], name: &str) -> Result<Option<ElfSymbol>, ParseError> {
    Ok(elf_dynsym_symbols(image)?
        .into_iter()
        .find(|s| s.name == name))
}

// ---------------------------------------------------------------------------
// Тесты
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    // ---------- фейковый бэкенд ----------
    #[derive(Default)]
    struct FakeBackend {
        paths: Vec<String>,
        load_map: HashMap<String, WineModref>,
        init_result: bool, // выставляется вручную перед тестами attach
        init_tys: Vec<u32>,
        marker_at_init: Vec<bool>,
        unload_calls: usize,
        gc_calls: usize,
        elf_load_calls: usize,
        dlsym_result: usize,
    }
    impl FakeBackend {
        fn new(init_result: bool) -> Self {
            FakeBackend {
                init_result,
                ..Default::default()
            }
        }
    }
    impl ModuleBackend for FakeBackend {
        fn pe_init_dll(&mut self, wm: &mut WineModref, ty: u32, _r: Lpvoid) -> bool {
            self.init_tys.push(ty);
            self.marker_at_init
                .push(wm.flags & WINE_MODREF_MARKER != 0);
            self.init_result
        }
        fn pe_load_library_ex_a(&mut self, path: &str, _f: Dword) -> Option<WineModref> {
            self.paths.push(path.to_string());
            self.load_map.get(path).cloned()
        }
        fn elf_load_library_ex_a(&mut self, _p: &str, _f: Dword) -> Option<WineModref> {
            self.elf_load_calls += 1;
            None
        }
        fn pe_unload_library(&mut self, _wm: &WineModref) {
            self.unload_calls += 1;
        }
        fn pe_find_exported_function(&mut self, _w: &WineModref, _f: &ProcAddressArg, _s: bool) -> Farproc {
            0xDEAD_0000
        }
        fn pe_find_near_function_name(&mut self, _w: &WineModref, _a: Farproc) -> Option<String> {
            None
        }
        fn elf_dlsym(&mut self, _w: &WineModref, _n: &str) -> Farproc {
            self.dlsym_result
        }
        fn garbage_collection(&mut self) {
            self.gc_calls += 1;
        }
    }

    fn wm(module: usize, filename: &str, ty: u32) -> WineModref {
        WineModref::new(ty, module, filename, filename)
    }

    // ---------- построение синтетических образов ----------
    fn put16(b: &mut [u8], off: usize, v: u16) {
        b[off..off + 2].copy_from_slice(&v.to_le_bytes());
    }
    fn put32(b: &mut [u8], off: usize, v: u32) {
        b[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn put64(b: &mut [u8], off: usize, v: u64) {
        b[off..off + 8].copy_from_slice(&v.to_le_bytes());
    }

    /// PE32: 1 секция RVA 0x1000<->file 0x200, export dir @RVA 0x1000 (size 0x100).
    fn build_pe(functions: &[u32], named: &[(&str, u16)], base: u32, forwarder: Option<(u32, &str)>) -> Vec<u8> {
        let mut b = vec![0u8; 0x400];
        b[0] = b'M';
        b[1] = b'Z';
        put32(&mut b, 0x3c, 0x80);
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        let coff = 0x84;
        put16(&mut b, coff, 0x14c);
        put16(&mut b, coff + 2, 1);
        put16(&mut b, coff + 16, 224);
        let opt = coff + 20;
        put16(&mut b, opt, 0x10b);
        put32(&mut b, opt + 28, 0x400000);
        put32(&mut b, opt + 60, 0x200);
        put32(&mut b, opt + 96, 0x1000);
        put32(&mut b, opt + 100, 0x100);
        let sec = opt + 224;
        b[sec..sec + 6].copy_from_slice(b".text\0");
        put32(&mut b, sec + 8, 0x200);
        put32(&mut b, sec + 12, 0x1000);
        put32(&mut b, sec + 16, 0x200);
        put32(&mut b, sec + 20, 0x200);
        // export layout
        let nf = functions.len() as u32;
        let nn = named.len() as u32;
        let funcs_rva = 0x1028u32;
        let names_rva = funcs_rva + 4 * nf;
        let ords_rva = names_rva + 4 * nn;
        let mut str_rva = ords_rva + 2 * nn;
        let dllname_rva = str_rva;
        str_rva += b"test.dll\0".len() as u32;
        let mut name_rvas = Vec::new();
        for (n, _) in named {
            name_rvas.push(str_rva);
            str_rva += n.len() as u32 + 1;
        }
        let foff = |rva: u32| -> usize { (rva - 0x1000 + 0x200) as usize };
        let dir = foff(0x1000);
        put32(&mut b, dir + 12, dllname_rva);
        put32(&mut b, dir + 16, base);
        put32(&mut b, dir + 20, nf);
        put32(&mut b, dir + 24, nn);
        put32(&mut b, dir + 28, funcs_rva);
        put32(&mut b, dir + 32, names_rva);
        put32(&mut b, dir + 36, ords_rva);
        for (i, f) in functions.iter().enumerate() {
            put32(&mut b, foff(funcs_rva) + 4 * i, *f);
        }
        for (i, r) in name_rvas.iter().enumerate() {
            put32(&mut b, foff(names_rva) + 4 * i, *r);
        }
        for (i, (_, o)) in named.iter().enumerate() {
            put16(&mut b, foff(ords_rva) + 2 * i, *o);
        }
        let dn = foff(dllname_rva);
        b[dn..dn + 9].copy_from_slice(b"test.dll\0");
        for (i, (n, _)) in named.iter().enumerate() {
            let o = foff(name_rvas[i]);
            b[o..o + n.len()].copy_from_slice(n.as_bytes());
        }
        if let Some((rva, text)) = forwarder {
            let o = foff(rva);
            b[o..o + text.len()].copy_from_slice(text.as_bytes());
        }
        b
    }

    fn build_elf64() -> Vec<u8> {
        let mut b = vec![0u8; 0x200];
        b[0] = 0x7f;
        b[1..4].copy_from_slice(b"ELF");
        b[4] = 2;
        b[5] = 1;
        b[6] = 1;
        put16(&mut b, 16, 3);
        put16(&mut b, 18, 0x3e);
        put64(&mut b, 24, 0x401000);
        put64(&mut b, 40, 160); // shoff (dynsym@64..136, strtab@136..149)
        put16(&mut b, 52, 64);
        put16(&mut b, 58, 64); // shentsize
        put16(&mut b, 60, 3); // shnum
        // dynsym @64: sym0 пустой, sym1 FuncA, sym2 FuncB
        let s1 = 64 + 24;
        put32(&mut b, s1, 1);
        b[s1 + 4] = 0x12;
        put16(&mut b, s1 + 6, 1);
        put64(&mut b, s1 + 8, 0x401000);
        put64(&mut b, s1 + 16, 0x20);
        let s2 = s1 + 24;
        put32(&mut b, s2, 7);
        put64(&mut b, s2 + 8, 0x402000);
        b[136..136 + 13].copy_from_slice(b"\0FuncA\0FuncB\0");
        // секции @160 x64: 0=null, 1=dynsym, 2=strtab
        let sec = |i: usize, typ: u32, off: u64, size: u64, link: u32, entsize: u64, b: &mut Vec<u8>| {
            let o = 160 + i * 64;
            put32(b, o + 4, typ);
            put64(b, o + 24, off);
            put64(b, o + 32, size);
            put32(b, o + 40, link);
            put64(b, o + 56, entsize);
        };
        sec(1, 11, 64, 72, 2, 24, &mut b);
        sec(2, 3, 136, 13, 0, 0, &mut b);
        b
    }

    // ---------- константы ----------
    #[test]
    fn constants_match_c_headers() {
        assert_eq!(MODULE32_PE, 1);
        assert_eq!(WINE_MODREF_MARKER, i32::MIN);
        assert_eq!(WINE_MODREF_PROCESS_ATTACHED, 0x04);
        assert_eq!(DLL_PROCESS_DETACH, 0);
        assert_eq!(DLL_PROCESS_ATTACH, 1);
        assert_eq!(ERROR_INVALID_HANDLE, 6);
        assert_eq!(ERROR_PROC_NOT_FOUND, 127);
        assert_eq!(ERROR_DLL_INIT_FAILED, 1114);
    }

    // ---------- список: find/lookup/remove ----------
    #[test]
    fn find_module_substring_from_head() {
        let mut l = ModuleLoader::new();
        l.mods.push(wm(0x1000, "dir/alpha.dll", MODULE32_PE));
        l.mods.push(wm(0x2000, "dir/beta.dll", MODULE32_PE));
        // голова — последний; общий префикс матчит его первым
        assert_eq!(l.find_module("dir/").unwrap().module, 0x2000);
        assert_eq!(l.find_module("alpha").unwrap().module, 0x1000);
        assert!(l.find_module("zzz").is_none());
        assert_eq!(l.find_module("").unwrap().module, 0x2000);
    }

    #[test]
    fn lookup_hmodule() {
        let mut l = ModuleLoader::new();
        l.mods.push(wm(0x1000, "a.dll", MODULE32_PE));
        assert_eq!(l.lookup_hmodule(0x1000).unwrap().filename, "a.dll");
        assert!(l.lookup_hmodule(0x9999).is_none());
    }

    #[test]
    fn remove_from_list_middle_and_single_quirk() {
        let mut l = ModuleLoader::new();
        for (m, n) in [(1usize, "a"), (2, "b"), (3, "c")] {
            l.mods.push(wm(m, n, MODULE32_PE));
        }
        assert!(l.remove_from_list(1));
        assert_eq!(l.mods.len(), 2);
        assert_eq!(l.mods[0].module, 1);
        assert_eq!(l.mods[1].module, 3);
        // quirk: один элемент сносится даже по чужому хэндлу
        let mut l2 = ModuleLoader::new();
        l2.mods.push(wm(0x1000, "only.dll", MODULE32_PE));
        assert!(l2.remove_from_list_by_handle(0x9999));
        assert!(l2.mods.is_empty());
        assert!(!l2.remove_from_list_by_handle(1));
    }

    // ---------- init_dll ----------
    #[test]
    fn init_dll_skip_flags_and_types() {
        let mut l = ModuleLoader::new();
        let mut skip1 = wm(1, "a", MODULE32_PE);
        skip1.flags = WINE_MODREF_DONT_RESOLVE_REFS;
        let mut skip2 = wm(2, "b", MODULE32_PE);
        skip2.flags = WINE_MODREF_LOAD_AS_DATAFILE;
        l.mods.push(skip1);
        l.mods.push(skip2);
        l.mods.push(wm(3, "c", MODULE32_ELF));
        l.mods.push(wm(4, "d", 999));
        let mut todo = TodoBackend;
        // pe_init_dll у TodoBackend — нейтральный false: TRUE для skip/ELF
        // возможен только если делегат для них не вызывается
        assert!(l.module_init_dll(0, &mut todo, DLL_PROCESS_ATTACH, 0));
        assert!(l.module_init_dll(1, &mut todo, DLL_PROCESS_ATTACH, 0));
        assert!(l.module_init_dll(2, &mut todo, DLL_PROCESS_ATTACH, 0)); // ELF no-op
        assert!(!l.module_init_dll(3, &mut todo, DLL_PROCESS_ATTACH, 0)); // default
    }

    #[test]
    fn init_dll_pe_delegates() {
        let mut l = ModuleLoader::new();
        l.mods.push(wm(1, "a", MODULE32_PE));
        let mut fake = FakeBackend::new(false);
        assert!(!l.module_init_dll(0, &mut fake, DLL_THREAD_ATTACH, 0));
        assert_eq!(fake.init_tys, vec![DLL_THREAD_ATTACH]);
    }

    // ---------- attach/detach ----------
    #[test]
    fn attach_inserts_before_init_and_sets_attached() {
        let mut l = ModuleLoader::new();
        let mut fake = FakeBackend::new(true);
        assert!(l.dll_process_attach(wm(0x400000, "x.dll", MODULE32_PE), &mut fake, 0));
        assert_eq!(l.mods.len(), 1);
        assert_eq!(fake.marker_at_init, vec![false]); // MARKER снят до init
        assert_ne!(l.mods[0].flags & WINE_MODREF_PROCESS_ATTACHED, 0);
        assert_eq!(fake.init_tys, vec![DLL_PROCESS_ATTACH]);
    }

    #[test]
    fn attach_early_return_when_already_attached() {
        let mut l = ModuleLoader::new();
        let mut w = wm(0x400000, "x.dll", MODULE32_PE);
        w.flags = WINE_MODREF_PROCESS_ATTACHED;
        let mut fake = FakeBackend::new(true);
        assert!(l.dll_process_attach(w, &mut fake, 0));
        assert!(l.mods.is_empty()); // повторно не вставлен
        assert!(fake.init_tys.is_empty());
    }

    #[test]
    fn detach_clears_attached_and_sends_detach() {
        let mut l = ModuleLoader::new();
        let mut fake = FakeBackend::new(true);
        assert!(l.dll_process_attach(wm(0x400000, "x.dll", MODULE32_PE), &mut fake, 0));
        l.dll_process_detach(0, false, &mut fake, 0);
        assert_eq!(l.mods[0].flags & WINE_MODREF_PROCESS_ATTACHED, 0);
        assert_eq!(fake.init_tys, vec![DLL_PROCESS_ATTACH, DLL_PROCESS_DETACH]);
    }

    // ---------- module_load_library_ex_a ----------
    #[test]
    fn module_load_bumps_refcount_and_restores_error() {
        let mut l = ModuleLoader::new();
        l.last_error = 99;
        let mut fake = FakeBackend::new(true);
        fake.load_map
            .insert("x.dll".into(), wm(0x400000, "x.dll", MODULE32_PE));
        let got = l.module_load_library_ex_a("x.dll", 0, 0, &mut fake).unwrap();
        assert_eq!(got.ref_count, 1);
        assert_eq!(l.last_error, 99);
    }

    #[test]
    fn module_load_failure_sets_file_not_found_and_elf_gating() {
        let mut l = ModuleLoader::new();
        let mut fake = FakeBackend::new(true);
        assert!(l.module_load_library_ex_a("no.dll", 0, 0, &mut fake).is_none());
        assert_eq!(l.last_error, ERROR_FILE_NOT_FOUND);
        assert_eq!(fake.elf_load_calls, 0); // #undef HAVE_LIBDL
        l.elf_fallback = true;
        assert!(l.module_load_library_ex_a("no.dll", 0, 0, &mut fake).is_none());
        assert_eq!(fake.elf_load_calls, 1);
    }

    // ---------- кандидаты путей ----------
    #[test]
    fn candidate_paths_relative_and_absolute() {
        // относительное: только .//name (попытка i=0 пропущена — как в C)
        assert_eq!(load_library_candidate_paths("x.dll"), vec![".//x.dll"]);
        // абсолютное: само имя, затем .///abs/...
        assert_eq!(
            load_library_candidate_paths("/abs/x.dll"),
            vec!["/abs/x.dll", ".///abs/x.dll"]
        );
    }

    // ---------- LoadLibraryExA энд-ту-энд ----------
    #[test]
    fn load_library_relative_success() {
        let mut l = ModuleLoader::new();
        l.last_error = 99;
        let mut fake = FakeBackend::new(true);
        fake.load_map
            .insert(".//x.dll".into(), wm(0x400000, ".//x.dll", MODULE32_PE));
        let h = l.load_library_ex_a(Some("x.dll"), 0, 0, &mut fake);
        assert_eq!(h, 0x400000);
        assert_eq!(fake.paths, vec![".//x.dll"]);
        assert_eq!(l.mods.len(), 1);
        assert_eq!(l.mods[0].ref_count, 1);
        assert_ne!(l.mods[0].flags & WINE_MODREF_PROCESS_ATTACHED, 0);
        assert_eq!(l.last_error, 99);
    }

    #[test]
    fn load_library_absolute_tries_both_candidates() {
        let mut l = ModuleLoader::new();
        let mut fake = FakeBackend::new(true);
        fake.load_map
            .insert(".///abs/x.dll".into(), wm(0x400000, ".///abs/x.dll", MODULE32_PE));
        let h = l.load_library_ex_a(Some("/abs/x.dll"), 0, 0, &mut fake);
        assert_eq!(h, 0x400000);
        assert_eq!(fake.paths, vec!["/abs/x.dll", ".///abs/x.dll"]);
    }

    #[test]
    fn load_library_null_and_already_loaded() {
        let mut l = ModuleLoader::new();
        let mut fake = FakeBackend::new(true);
        assert_eq!(l.load_library_ex_a(None, 0, 0, &mut fake), 0);
        assert_eq!(l.last_error, ERROR_INVALID_PARAMETER);
        l.mods.push(wm(0x400000, "dir/x.dll", MODULE32_PE));
        assert_eq!(l.load_library_ex_a(Some("x.dll"), 0, 0, &mut fake), 0x400000);
        assert!(fake.paths.is_empty()); // FindModule-хит, бэкенд не дёргался
    }

    #[test]
    fn load_library_attach_failure_frees_and_removes() {
        let mut l = ModuleLoader::new();
        let mut fake = FakeBackend::new(false); // init провалится
        fake.load_map
            .insert(".//x.dll".into(), wm(0x400000, ".//x.dll", MODULE32_PE));
        let h = l.load_library_ex_a(Some("x.dll"), 0, 0, &mut fake);
        assert_eq!(h, 0);
        assert_eq!(l.last_error, ERROR_DLL_INIT_FAILED);
        assert!(l.mods.is_empty());
        assert_eq!(fake.unload_calls, 1); // MODULE_FreeLibrary -> PE_UnloadLibrary
        assert_eq!(fake.init_tys, vec![DLL_PROCESS_ATTACH, DLL_PROCESS_DETACH]);
    }

    // ---------- FreeLibrary ----------
    #[test]
    fn free_library_unknown_handle() {
        let mut l = ModuleLoader::new();
        let mut fake = FakeBackend::new(true);
        assert_eq!(l.free_library(0x9999, &mut fake), FALSE);
        assert_eq!(l.last_error, ERROR_INVALID_HANDLE);
        assert_eq!(fake.gc_calls, 0);
    }

    #[test]
    fn free_library_success_and_gc_when_empty() {
        let mut l = ModuleLoader::new();
        let mut fake = FakeBackend::new(true);
        assert!(l.dll_process_attach(wm(0x400000, "x.dll", MODULE32_PE), &mut fake, 0));
        assert_eq!(l.free_library(0x400000, &mut fake), TRUE);
        assert!(l.mods.is_empty());
        assert_eq!(fake.unload_calls, 1);
        assert_eq!(fake.gc_calls, 1); // список опустел -> my_garbagecollection()
    }

    // ---------- PE-парсинг по срезу ----------
    #[test]
    fn pe_header_and_exports_parse() {
        let img = build_pe(&[0x1100, 0x1200], &[("FuncA", 0), ("FuncB", 1)], 1, None);
        assert_eq!(identify_image(&img), ImageKind::Pe);
        let info = parse_pe_header(&img).unwrap();
        assert!(!info.is64);
        assert_eq!(info.machine, 0x14c);
        assert_eq!(info.image_base, 0x400000);
        assert_eq!(info.export_rva, 0x1000);
        assert_eq!(info.sections.len(), 1);
        assert_eq!(pe_rva_to_offset(&info, 0x1000), Some(0x200));
        assert_eq!(pe_rva_to_offset(&info, 0x9999), None);
        let ex = parse_pe_exports(&img).unwrap();
        assert_eq!(ex.base, 1);
        assert_eq!(ex.functions, vec![0x1100, 0x1200]);
        assert_eq!(ex.named[1].name, "FuncB");
    }

    #[test]
    fn pe_export_lookup_name_ordinal_forwarder() {
        let img = build_pe(&[0x1100, 0x1200], &[("FuncA", 0), ("FuncB", 1)], 1, None);
        assert_eq!(
            pe_export_lookup(&img, &ProcAddressArg::Name("FuncB")).unwrap(),
            PeExportResolved::Function { rva: 0x1200, ordinal: 1, name: Some("FuncB".into()) }
        );
        assert_eq!(
            pe_export_lookup(&img, &ProcAddressArg::Ordinal(1)).unwrap(),
            PeExportResolved::Function { rva: 0x1100, ordinal: 0, name: Some("FuncA".into()) }
        );
        assert_eq!(
            pe_export_lookup(&img, &ProcAddressArg::Name("Nope")),
            Err(ParseError::NameNotFound)
        );
        assert_eq!(
            pe_export_lookup(&img, &ProcAddressArg::Ordinal(7)),
            Err(ParseError::OrdinalOutOfRange)
        );
        let fwd = build_pe(&[0x1080, 0x1200], &[("FuncA", 0)], 1, Some((0x1080, "OTHER.FuncX")));
        assert_eq!(
            pe_export_lookup(&fwd, &ProcAddressArg::Name("FuncA")).unwrap(),
            PeExportResolved::Forward {
                module: "OTHER".into(),
                func: "FuncX".into(),
                name: Some("FuncA".into()),
            }
        );
    }

    #[test]
    fn pe_find_names_exact_and_near() {
        let img = build_pe(&[0x1100, 0x1200], &[("FuncA", 0), ("FuncB", 1)], 1, None);
        assert_eq!(pe_find_function_name(&img, 0x1200), Some("FuncB".into()));
        assert_eq!(pe_find_function_name(&img, 0x1300), None);
        // Восходящий порядок: near-условие C никогда не срабатывает
        assert_eq!(pe_find_near_function_name(&img, 0x1150), None);
        // Обратный порядок имён: j=1, prev(0x1200)>=0x1150 && 0x1100<0x1150 -> name[0]
        let rev = build_pe(&[0x1100, 0x1200], &[("FuncB", 1), ("FuncA", 0)], 1, None);
        assert_eq!(pe_find_near_function_name(&rev, 0x1150), Some("FuncB".into()));
    }

    #[test]
    fn pe_parse_errors() {
        assert_eq!(identify_image(b"hello world, not an image at all........"), ImageKind::Unknown);
        assert!(matches!(parse_pe_header(&[]), Err(ParseError::Truncated { .. })));
        let mut bad = build_pe(&[0x1100], &[("F", 0)], 1, None);
        bad[0] = b'Z';
        assert_eq!(parse_pe_header(&bad), Err(ParseError::BadMz));
        let mut bad2 = build_pe(&[0x1100], &[("F", 0)], 1, None);
        bad2[0x80] = b'X';
        assert_eq!(parse_pe_header(&bad2), Err(ParseError::BadPeSignature));
        let img = build_pe(&[0x1100], &[("F", 0)], 1, None);
        let trunc = &img[..0x210]; // export dir цел, таблицы за концом файла
        assert!(parse_pe_exports(trunc).is_err());
    }

    // ---------- GetProcAddress по реальному образу ----------
    #[test]
    fn get_proc_address_pe_by_image_and_forwarder() {
        let mut l = ModuleLoader::new();
        let mut other = wm(0x500000, "OTHER.dll", MODULE32_PE);
        other.image = build_pe(&[0x1100], &[("FuncX", 0)], 1, None);
        let mut main = wm(0x400000, "main.dll", MODULE32_PE);
        main.image = build_pe(&[0x1080, 0x1200], &[("FuncA", 0), ("FuncB", 1)], 1, Some((0x1080, "OTHER.FuncX")));
        l.mods.push(other);
        l.mods.push(main);
        let mut todo = TodoBackend; // не должен дёргаться: image заполнен
        assert_eq!(
            l.get_proc_address(0x400000, ProcAddressArg::Name("FuncB"), &mut todo),
            0x401200
        );
        assert_eq!(
            l.get_proc_address(0x400000, ProcAddressArg::Ordinal(2), &mut todo),
            0x401200
        );
        // forwarder FuncA -> OTHER.FuncX
        assert_eq!(
            l.get_proc_address(0x400000, ProcAddressArg::Name("FuncA"), &mut todo),
            0x501100
        );
        assert_eq!(l.get_proc_address(0x400000, ProcAddressArg::Name("Nope"), &mut todo), 0);
        assert_eq!(l.last_error, ERROR_PROC_NOT_FOUND);
        assert_eq!(l.get_proc_address(0x9999, ProcAddressArg::Name("FuncA"), &mut todo), 0);
        assert_eq!(l.last_error, ERROR_INVALID_HANDLE);
    }

    #[test]
    fn get_proc_address_without_image_delegates_to_backend() {
        let mut l = ModuleLoader::new();
        l.mods.push(wm(0x400000, "x.dll", MODULE32_PE)); // image пуст
        let mut fake = FakeBackend::new(true);
        assert_eq!(
            l.get_proc_address(0x400000, ProcAddressArg::Name("F"), &mut fake),
            0xDEAD_0000
        );
    }

    #[test]
    fn get_proc_address_elf_only_with_fallback() {
        let mut l = ModuleLoader::new();
        l.mods.push(wm(0x400000, "libx.so", MODULE32_ELF));
        let mut fake = FakeBackend::new(true);
        fake.dlsym_result = 0xBEEF;
        // по умолчанию (как #undef HAVE_LIBDL в C) — default-ветка
        assert_eq!(l.get_proc_address(0x400000, ProcAddressArg::Name("F"), &mut fake), 0);
        assert_eq!(l.last_error, ERROR_INVALID_HANDLE);
        l.elf_fallback = true;
        assert_eq!(l.get_proc_address(0x400000, ProcAddressArg::Name("F"), &mut fake), 0xBEEF);
    }

    #[test]
    fn find_near_via_loader_by_image() {
        let mut l = ModuleLoader::new();
        let mut m = wm(0x400000, "x.dll", MODULE32_PE);
        m.image = build_pe(&[0x1100, 0x1200], &[("FuncB", 1), ("FuncA", 0)], 1, None);
        l.mods.push(m);
        let mut todo = TodoBackend;
        assert_eq!(
            l.find_near_function_name(0x401150, &mut todo),
            Some("FuncB".into())
        );
        assert_eq!(l.find_near_function_name(0x499999, &mut todo), None);
    }

    // ---------- ELF-парсинг по срезу ----------
    #[test]
    fn elf_header_sections_dynsym() {
        let img = build_elf64();
        assert_eq!(identify_image(&img), ImageKind::Elf);
        let info = parse_elf_header(&img).unwrap();
        assert!(info.is64 && info.little_endian);
        assert_eq!(info.elf_type, 3);
        assert_eq!(info.machine, 0x3e);
        assert_eq!(info.entry, 0x401000);
        assert_eq!(info.shnum, 3);
        let secs = parse_elf_sections(&img, &info).unwrap();
        assert_eq!(secs[1].typ, 11); // SHT_DYNSYM
        let syms = elf_dynsym_symbols(&img).unwrap();
        assert_eq!(syms.len(), 3);
        assert_eq!(syms[1].name, "FuncA");
        assert_eq!(syms[1].value, 0x401000);
        let found = elf_find_symbol(&img, "FuncB").unwrap().unwrap();
        assert_eq!(found.value, 0x402000);
        assert!(elf_find_symbol(&img, "Nope").unwrap().is_none());
        assert_eq!(parse_elf_header(b"nope"), Err(ParseError::BadElfMagic));
    }

    // ---------- LinuxBackend (реальный mmap/dlopen FFI) ----------
    #[cfg(target_os = "linux")]
    fn temp_pe_path(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("w3b092_{}_{}.dll", tag, std::process::id()))
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn linux_elf_helpers_c_semantics() {
        assert_eq!(linux_elf_sobasename("dir/DivX.DLL"), "divx");
        assert_eq!(linux_elf_sobasename("C:\\codecs\\Xvid.dll"), "xvid");
        assert_eq!(linux_elf_sobasename("libm.so.6"), "libm.so"); // quirk C
        assert_eq!(linux_elf_sobasename("noext"), "noext");
        assert_eq!(linux_elf_load_candidates("divx.dll"), vec!["divx.so"]);
        assert_eq!(
            linux_elf_load_candidates("libm.so.6"),
            vec!["libm.so.6", "libm.so.so"]
        );
        assert_eq!(
            linux_elf_load_candidates("/a/libx.so"),
            vec!["/a/libx.so", "libx.so"]
        );
        assert_eq!(
            linux_extra_ld_candidates("/a:/b/", "x.so"),
            vec!["/a/x.so", "/b/x.so"]
        );
        assert_eq!(
            linux_extra_ld_candidates(":/a", "x.so"),
            vec!["x.so", "/a/x.so"]
        );
        assert!(linux_extra_ld_candidates("", "x.so").is_empty());
        assert_eq!(linux_basename("/a/b/x.dll"), "x.dll");
        assert_eq!(linux_basename("C:\\x\\y.dll"), "y.dll");
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn linux_backend_pe_mmap_find_unload_and_loader_e2e() {
        let path = temp_pe_path("mmap");
        let img = build_pe(&[0x1100, 0x1200], &[("FuncA", 0), ("FuncB", 1)], 1, None);
        std::fs::write(&path, &img).unwrap();
        let path_str = path.to_str().unwrap().to_string();

        let mut backend = LinuxBackend::new();
        let loaded = backend.pe_load_library_ex_a(&path_str, 0).expect("mmap PE");
        assert_eq!(loaded.module_type, MODULE32_PE);
        assert_ne!(loaded.module, 0);
        assert!(loaded.image.is_empty()); // zero-copy: байты в storage бэкенда
        assert_eq!(backend.pe_mapping_count(), 1);
        let slice = backend.pe_image_slice(loaded.module).expect("storage slice");
        assert_eq!(slice.len(), img.len());
        assert_eq!(&slice[0..2], b"MZ");

        // pe_find_* бэкенда — по срезу из storage (image у modref пуст).
        assert_eq!(
            backend.pe_find_exported_function(&loaded, &ProcAddressArg::Name("FuncB"), true),
            loaded.module + 0x1200
        );
        assert_eq!(
            backend.pe_find_exported_function(&loaded, &ProcAddressArg::Name("Nope"), true),
            0
        );
        assert_eq!(
            backend.pe_find_exported_function(&loaded, &ProcAddressArg::Ordinal(2), true),
            loaded.module + 0x1200
        );
        // Восходящие имена: near-условие C (как в image-тесте) не срабатывает.
        assert_eq!(
            backend.pe_find_near_function_name(&loaded, loaded.module + 0x1150),
            None
        );

        // E2E через ModuleLoader: load_library_ex_a маппит, GetProcAddress
        // делегирует бэкенду (image пуст), FreeLibrary отмапливает + GC.
        let mut l = ModuleLoader::new();
        let h = l.load_library_ex_a(Some(&path_str), 0, 0, &mut backend);
        assert_ne!(h, 0);
        assert_ne!(h, loaded.module); // второй mmap — свой адрес
        assert_eq!(
            l.get_proc_address(h, ProcAddressArg::Name("FuncA"), &mut backend),
            h + 0x1100
        );
        assert_eq!(l.free_library(h, &mut backend), TRUE);
        assert!(l.mods.is_empty());
        // GC при опустевшем списке выгружает ВСЁ storage бэкенда, включая
        // прямую (вне loader) запись `loaded` — она теперь orphan.
        assert_eq!(backend.pe_mapping_count(), 0);
        assert!(backend.pe_image_slice(loaded.module).is_none());
        assert_eq!(backend.garbage_collection_calls(), 1); // список опустел
        // Повторная выгрузка по клону — no-op, без двойного munmap.
        backend.pe_unload_library(&loaded);
        assert_eq!(backend.pe_mapping_count(), 0);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn linux_backend_rejects_non_pe_and_missing() {
        let path = temp_pe_path("bad");
        std::fs::write(&path, b"hello world, not an image at all........").unwrap();
        let mut backend = LinuxBackend::new();
        assert!(backend
            .pe_load_library_ex_a(path.to_str().unwrap(), 0)
            .is_none());
        assert_eq!(backend.pe_mapping_count(), 0);
        assert!(backend
            .pe_load_library_ex_a("/nonexistent/w3b092_nope.dll", 0)
            .is_none());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn linux_backend_pe_find_fallback_to_wm_image() {
        let mut backend = LinuxBackend::new(); // storage пуст
        let mut w = wm(0x400000, "x.dll", MODULE32_PE);
        w.image = build_pe(&[0x1100, 0x1200], &[("FuncB", 1), ("FuncA", 0)], 1, None);
        assert_eq!(
            backend.pe_find_near_function_name(&w, 0x401150),
            Some("FuncB".into())
        );
        assert_eq!(
            backend.pe_find_exported_function(&w, &ProcAddressArg::Name("FuncA"), true),
            0x401100
        );
        // Forwarder бэкенд не резолвит (шов): loader-уровень нужен.
        let mut fwd = wm(0x400000, "f.dll", MODULE32_PE);
        fwd.image = build_pe(&[0x1080, 0x1200], &[("FuncA", 0)], 1, Some((0x1080, "OTHER.FuncX")));
        assert_eq!(
            backend.pe_find_exported_function(&fwd, &ProcAddressArg::Name("FuncA"), true),
            0
        );
        // Нет ни storage, ни image — честные 0/None, без паники.
        let empty = wm(0x400000, "e.dll", MODULE32_PE);
        assert_eq!(
            backend.pe_find_exported_function(&empty, &ProcAddressArg::Name("F"), true),
            0
        );
        assert_eq!(backend.pe_find_near_function_name(&empty, 0x401000), None);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn linux_backend_pe_init_dll_seam() {
        let mut backend = LinuxBackend::new();
        let mut w = wm(0x400000, "x.dll", MODULE32_PE);
        w.image = build_pe(&[0x1100], &[("F", 0)], 1, None); // char=0, entry=0
        // C пропускает вызов при !DLL || entry==0 -> TRUE.
        assert!(backend.pe_init_dll(&mut w, DLL_PROCESS_ATTACH, 0));
        assert_eq!(backend.unsupported_dll_main_calls(), 0);
        // DLL + entrypoint: исполнение на Linux не поддерживается -> FALSE.
        put16(&mut w.image, 0x84 + 18, LF_IMAGE_FILE_DLL);
        put32(&mut w.image, 0x84 + 20 + 16, 0x1100);
        assert!(!backend.pe_init_dll(&mut w, DLL_PROCESS_ATTACH, 0));
        assert_eq!(backend.unsupported_dll_main_calls(), 1);
        // Нет байт образа — FALSE без паники и без счётчика.
        let mut empty = wm(0x1234, "e.dll", MODULE32_PE);
        assert!(!backend.pe_init_dll(&mut empty, DLL_PROCESS_ATTACH, 0));
        assert_eq!(backend.unsupported_dll_main_calls(), 1);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn linux_backend_elf_dlopen_dlsym_loader() {
        let mut backend = LinuxBackend::new();
        let loaded = backend
            .elf_load_library_ex_a("libm.so.6", 0)
            .expect("dlopen libm.so.6");
        assert_eq!(loaded.module_type, MODULE32_ELF);
        assert_ne!(loaded.module, 0);
        assert_eq!(backend.dl_handle_count(), 1);
        assert_eq!(backend.dl_handle(loaded.module), Some(loaded.module));

        let sqrt_addr = backend.elf_dlsym(&loaded, "sqrt");
        assert_ne!(sqrt_addr, 0);
        assert_eq!(backend.elf_dlsym(&loaded, "w3b092_no_such_symbol_xyz"), 0);
        assert!(backend.last_dl_error().is_some());

        // Loader-путь ELF (только с elf_fallback, как в C-сборке).
        let mut l = ModuleLoader::new();
        l.elf_fallback = true;
        l.mods.push(loaded.clone());
        assert_eq!(
            l.get_proc_address(loaded.module, ProcAddressArg::Name("sqrt"), &mut backend),
            sqrt_addr
        );
        assert_eq!(
            l.get_proc_address(loaded.module, ProcAddressArg::Name("nope_xyz"), &mut backend),
            0
        );
        assert_eq!(l.last_error, ERROR_PROC_NOT_FOUND);

        // Несуществующая библиотека — None + текст dlerror.
        assert!(backend
            .elf_load_library_ex_a("libw3b092_no_such_lib_xyz.so", 0)
            .is_none());
        assert!(backend.last_dl_error().is_some());

        // Выгрузка: dlclose, хэндл убран из storage; dlsym после — 0.
        backend.pe_unload_library(&loaded);
        assert_eq!(backend.dl_handle_count(), 0);
        assert_eq!(backend.dl_handle(loaded.module), None);
        assert_eq!(backend.elf_dlsym(&loaded, "sqrt"), 0);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn linux_backend_garbage_collection_releases_storage() {
        let path = temp_pe_path("gc");
        std::fs::write(&path, build_pe(&[0x1100], &[("F", 0)], 1, None)).unwrap();
        let mut backend = LinuxBackend::new();
        let pe = backend
            .pe_load_library_ex_a(path.to_str().unwrap(), 0)
            .expect("PE mmap");
        let elf = backend
            .elf_load_library_ex_a("libm.so.6", 0)
            .expect("dlopen libm");
        assert_eq!(backend.pe_mapping_count(), 1);
        assert_eq!(backend.dl_handle_count(), 1);
        backend.garbage_collection();
        assert_eq!(backend.garbage_collection_calls(), 1);
        assert_eq!(backend.pe_mapping_count(), 0);
        assert_eq!(backend.dl_handle_count(), 0);
        assert!(backend.pe_image_slice(pe.module).is_none());
        // После GC выгрузка по тем же modref — безопасный no-op.
        backend.pe_unload_library(&pe);
        backend.pe_unload_library(&elf);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn todo_backend_neutral_defaults() {
        let mut t = TodoBackend;
        let mut wm = WineModref::default();
        assert!(!t.pe_init_dll(&mut wm, DLL_PROCESS_ATTACH, 0));
        assert!(t.pe_load_library_ex_a("x.dll", 0).is_none());
        assert!(t.elf_load_library_ex_a("libx.so", 0).is_none());
        t.pe_unload_library(&wm); // no-op
        assert_eq!(
            t.pe_find_exported_function(&wm, &ProcAddressArg::Name("F"), true),
            0
        );
        assert_eq!(t.pe_find_near_function_name(&wm, 0x401000), None);
        assert_eq!(t.elf_dlsym(&wm, "F"), 0);
        t.garbage_collection(); // no-op
    }
}
