//! Порт `xash3d/engine/fs_int.h` (141 строка) — internal interface файловой
//! системы движка Xash3D: версия API, структуры поиска, флаги search path и
//! таблица колбэков [`fs_api_t`], экспортируемая движком через `FS_GetAPI`.
//!
//! Все типы — `#[repr(C)]`, имена полей/типов сохранены как в C (поэтому
//! crate-level `allow(non_snake_case, non_camel_case_types)`).
//!
//! Типы-зависимости из других заголовков (`qboolean`, `off_t`, `PATH_MAX`,
//! `va_list`, полные определения `pack_s`/`wfile_s`) здесь локальные и
//! помечены `dedup` — при интеграции заменить едиными определениями проекта,
//! не меняя ABI этого файла (см. `SUMMARY.md`, раздел NEEDS).

#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::{c_char, c_int, c_void};

// ---------------------------------------------------------------------------
// Dedup-заглушки зависимостей (НЕ из fs_int.h, а из соседних заголовков)
// ---------------------------------------------------------------------------

/// `dedup`: `qboolean` из `common/xash3d_types.h`.
/// В C — `enum { false, true }`, в C++ — `typedef int`; ABI в обоих случаях
/// одинакова: обычный `int`. Значения: 0 = false, 1 = true.
pub type qboolean = c_int;

/// `dedup`: `fs_offset_t` — в C это `off_t` из `<unistd.h>`
/// (`#ifndef FS_OFFSET_T_DEFINED`). На Linux/glibc (x86_64, aarch64)
/// `off_t` = `long` = 64 бит.
pub type fs_offset_t = std::os::raw::c_long;
/// Rust-алиас для [`fs_offset_t`].
pub type FsOffsetT = fs_offset_t;

/// `dedup`: `PATH_MAX` из `<limits.h>` (glibc/Linux) — длина
/// `searchpath_t::filename`. На других платформах значение может отличаться.
pub const PATH_MAX: usize = 4096;

/// `dedup`: `va_list` (`<stdarg.h>`) как opaque alias.
///
/// Точное представление `va_list` платформенно: SysV — указатель на массив
/// `__va_list_tag`, MSVC — `char*`. Везде это один указатель размером с
/// `*mut c_void`, поэтому для сигнатуры [`PFN_FS_VPrintf`] используется этот
/// alias. Реализация, реально разбирающая `va_list`, должна опираться на
/// платформенное определение из единого dedup-места (см. NEEDS в SUMMARY.md).
pub type va_list = *mut c_void;

// ---------------------------------------------------------------------------
// Константы API (1-в-1 из fs_int.h)
// ---------------------------------------------------------------------------

/// `#define FS_API_VERSION 1` — поле `fs_api_t::version` должно равняться этому.
pub const FS_API_VERSION: c_int = 1;

/// `#define FS_API_EXPORT "FS_GetAPI"` — имя экспортируемой движком функции
/// типа [`pfnFS_GetAPI`].
pub const FS_API_EXPORT: &str = "FS_GetAPI";

/// `FS_GetAPI` как C-строка с завершающим нулём (для `dlsym`/FFI-поиска).
pub const FS_API_EXPORT_C: &[u8; 10] = b"FS_GetAPI\0";

// ---------------------------------------------------------------------------
// Непрозрачные (opaque) структуры: в fs_int.h только forward declaration
// ---------------------------------------------------------------------------
//
// В C `file_t`, `struct pack_s` и `struct wfile_s` здесь неполные типы
// (полные определения живут в engine/common/filesystem.h и внутренностях
// файловой системы). Для ABI этого заголовка важны только указатели на них,
// поэтому в Rust они представлены нулеразмерными opaque-структурами.
// TODO(dedup): заменить полными определениями из filesystem.h при интеграции.

/// `typedef struct file_s file_t;` — обычный (открытый) файл. Opaque.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct file_s {
    _private: [u8; 0],
}
/// C-имя типа файла.
pub type file_t = file_s;

/// `struct pack_s` — открытый .pak архив. Здесь только forward declaration
/// (`struct pack_s *pack`), полное определение — в filesystem.h. Opaque.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct pack_s {
    _private: [u8; 0],
}
/// Alias полного имени `pack_s` в стиле проекта.
pub type pack_t = pack_s;

/// `struct wfile_s` — открытый .wad файл. Здесь только forward declaration
/// (`struct wfile_s *wad`), полное определение — в filesystem.h. Opaque.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct wfile_s {
    _private: [u8; 0],
}
/// Alias полного имени `wfile_s` в стиле проекта.
pub type wfile_t = wfile_s;

// ---------------------------------------------------------------------------
// Структуры результата поиска и пути поиска
// ---------------------------------------------------------------------------

/// `typedef struct { ... } search_t;` — результат `FS_Search`:
/// массив имён, найденный буфер со всеми строками подряд.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct search_t {
    pub numfilenames: c_int,
    /// `char **filenames` — массив указателей на строки по отдельности.
    pub filenames: *mut *mut c_char,
    /// `char *filenamesbuffer` — один буфер, где все строки лежат подряд.
    pub filenamesbuffer: *mut c_char,
}
/// Rust-алиас для [`search_t`].
pub type SearchT = search_t;

/// `typedef struct searchpath_s { ... } searchpath_t;` — один элемент
/// цепочки search path (непустой `next` — следующий элемент, `NULL` — конец).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct searchpath_s {
    pub filename: [c_char; PATH_MAX],
    pub pack: *mut pack_s,
    pub wad: *mut wfile_s,
    pub flags: c_int,
    pub next: *mut searchpath_s,
}
/// C-имя типа пути поиска.
pub type searchpath_t = searchpath_s;

/// Вручную: `derive(Default)` не работает для `[c_char; 4096]`
/// (Default для массивов реализован только до длины 32).
impl Default for searchpath_s {
    fn default() -> Self {
        Self {
            filename: [0; PATH_MAX],
            pack: std::ptr::null_mut(),
            wad: std::ptr::null_mut(),
            flags: 0,
            next: std::ptr::null_mut(),
        }
    }
}

// ---------------------------------------------------------------------------
// Флаги filesystem (макросы -> константы u32, как `(1U << n)` в C)
// ---------------------------------------------------------------------------

/// `FS_STATIC_PATH (1U << 0)` — `FS_ClearSearchPath` игнорирует этот путь.
pub const FS_STATIC_PATH: u32 = 1 << 0;
/// `FS_NOWRITE_PATH (1U << 1)` — запрещает делать этот путь write-директорией
/// (по умолчанию последней добавленной gamedir становится writedir).
pub const FS_NOWRITE_PATH: u32 = 1 << 1;
/// `FS_GAMEDIR_PATH (1U << 2)` — просто маркер gamedir-пути.
pub const FS_GAMEDIR_PATH: u32 = 1 << 2;
/// `FS_CUSTOM_PATH (1U << 3)` — разрешён поиск карт (map search).
pub const FS_CUSTOM_PATH: u32 = 1 << 3;
/// `FS_GAMERODIR_PATH (1U << 4)` — регистронезависимый путь (sic: в C именно
/// `GAMERODIR`, имя сохранено как есть).
pub const FS_GAMERODIR_PATH: u32 = 1 << 4;

/// `FS_GAMEDIRONLY_SEARCH_FLAGS (FS_GAMEDIR_PATH | FS_CUSTOM_PATH | FS_GAMERODIR_PATH)`
pub const FS_GAMEDIRONLY_SEARCH_FLAGS: u32 = FS_GAMEDIR_PATH | FS_CUSTOM_PATH | FS_GAMERODIR_PATH;

// ---------------------------------------------------------------------------
// Типы колбэков fs_api_t
// ---------------------------------------------------------------------------
//
// Все указатели в таблице — `Option<unsafe extern "C" fn(...)>`: `None`
// соответствует C `NULL` (колбэк не предоставлен).
//
// SAFETY для вызывающего: каждый колбэк обязан вызываться с соблюдением
// C-контракта исходного заголовка — аргументы `*const c_char` должны быть
// валидными NUL-терминированными строками на время вызова; `*mut file_t`
// должен быть живым хэндлом, полученным из `FS_Open` (или из движка);
// буферы `FS_Read`/`FS_Write` должны быть валидны на `buffersize`/`datasize`
// байт; `FS_VPrintf`/`Msg` — особые правила (см. их типы).

/// `file_t *(*FS_Open)(const char *filepath, const char *mode, qboolean gamedironly)`
pub type PFN_FS_Open = unsafe extern "C" fn(*const c_char, *const c_char, qboolean) -> *mut file_t;
/// `int (*FS_Close)(file_t *file)`
pub type PFN_FS_Close = unsafe extern "C" fn(*mut file_t) -> c_int;
/// `fs_offset_t (*FS_Tell)(file_t *file)`
pub type PFN_FS_Tell = unsafe extern "C" fn(*mut file_t) -> fs_offset_t;
/// `int (*FS_Seek)(file_t *file, fs_offset_t offset, int whence)`
/// (`whence` — как в stdio: `SEEK_SET`/`SEEK_CUR`/`SEEK_END`).
pub type PFN_FS_Seek = unsafe extern "C" fn(*mut file_t, fs_offset_t, c_int) -> c_int;
/// `fs_offset_t (*FS_Read)(file_t *file, void *buffer, size_t buffersize)`
pub type PFN_FS_Read = unsafe extern "C" fn(*mut file_t, *mut c_void, usize) -> fs_offset_t;
/// `fs_offset_t (*FS_Write)(file_t *file, const void *data, size_t datasize)`
pub type PFN_FS_Write = unsafe extern "C" fn(*mut file_t, *const c_void, usize) -> fs_offset_t;
/// `int (*FS_VPrintf)(file_t *file, const char *format, va_list ap)`
///
/// SAFETY: `ap` обязан быть валидным `va_list` для `format`, потреблённым
/// ровно один раз (как в C после `va_start`/`va_end`).
pub type PFN_FS_VPrintf = unsafe extern "C" fn(*mut file_t, *const c_char, va_list) -> c_int;
/// `int (*FS_Getc)(file_t *file)`
pub type PFN_FS_Getc = unsafe extern "C" fn(*mut file_t) -> c_int;
/// `qboolean (*FS_Eof)(file_t *file)`
pub type PFN_FS_Eof = unsafe extern "C" fn(*mut file_t) -> qboolean;
/// `void (*FS_CreatePath)(char *path)` — обратите внимание: `path` не `const`,
/// колбэк вправе модифицировать строку (mkdir-эквивалент по пути).
pub type PFN_FS_CreatePath = unsafe extern "C" fn(*mut c_char);
/// `void (*FS_AddGameDirectory)(const char *, int)`
pub type PFN_FS_AddGameDirectory = unsafe extern "C" fn(*const c_char, c_int);
/// `search_t *(*FS_Search)(const char *pattern, int caseinsensitive, int gamedironly)`
pub type PFN_FS_Search = unsafe extern "C" fn(*const c_char, c_int, c_int) -> *mut search_t;
/// `fs_offset_t (*FS_FileSize)(const char *filename, qboolean gamedironly)`
pub type PFN_FS_FileSize = unsafe extern "C" fn(*const c_char, qboolean) -> fs_offset_t;
/// `fs_offset_t (*FS_FileTime)(const char *filename, qboolean gamedironly)`
pub type PFN_FS_FileTime = unsafe extern "C" fn(*const c_char, qboolean) -> fs_offset_t;
/// `const char *(*FS_GetDiskPath)(const char *name, qboolean gamedironly)`
pub type PFN_FS_GetDiskPath = unsafe extern "C" fn(*const c_char, qboolean) -> *const c_char;
/// `searchpath_t *(*FS_FindFile)(const char *name, int *index, qboolean gamedironly)`
pub type PFN_FS_FindFile =
    unsafe extern "C" fn(*const c_char, *mut c_int, qboolean) -> *mut searchpath_s;
/// `searchpath_t *(*FS_GetSearchPaths)()`
pub type PFN_FS_GetSearchPaths = unsafe extern "C" fn() -> *mut searchpath_s;
/// `qboolean (*FS_AddPack_Fullpath)(const char *pakfile, qboolean *already_loaded, qboolean keep_plain_dirs, int flags)`
pub type PFN_FS_AddPack_Fullpath =
    unsafe extern "C" fn(*const c_char, *mut qboolean, qboolean, c_int) -> qboolean;
/// `void (*Msg)(const char *pMsg, ...)` — вариадический лог-колбэк.
///
/// SAFETY: дополнительные аргументы должны точно соответствовать
/// формат-строке `pMsg` и быть переданы по C-правилам вараргсов; вызов из
/// Rust требует `unsafe` и аккуратной передачи типов.
pub type PFN_Msg = unsafe extern "C" fn(*const c_char, ...);
/// `void *(*_Mem_Alloc)(size_t size, const char *filename, int fileline)`
pub type PFN_Mem_Alloc = unsafe extern "C" fn(usize, *const c_char, c_int) -> *mut c_void;
/// `void (*_Mem_Free)(void *data, const char *filename, int fileline)`
pub type PFN_Mem_Free = unsafe extern "C" fn(*mut c_void, *const c_char, c_int);

// ---------------------------------------------------------------------------
// Главная таблица API
// ---------------------------------------------------------------------------

/// `typedef struct fs_api_s { ... } fs_api_t;` — таблица, которую движок
/// заполняет и отдаёт через экспортируемую функцию [`pfnFS_GetAPI`].
///
/// SAFETY: см. общий SAFETY-блок у типов колбэков выше. Поле `version`
/// должно равняться [`FS_API_VERSION`]; остальные поля — либо валидные
/// C-функции с точными сигнатурами, либо `None` (= C `NULL`).
#[repr(C)]
pub struct fs_api_t {
    /// Версия API; должна быть равна [`FS_API_VERSION`].
    pub version: c_int,
    /// fopen-эквивалент движка.
    pub FS_Open: Option<PFN_FS_Open>,
    /// fclose-эквивалент.
    pub FS_Close: Option<PFN_FS_Close>,
    /// ftell-эквивалент.
    pub FS_Tell: Option<PFN_FS_Tell>,
    /// fseek-эквивалент.
    pub FS_Seek: Option<PFN_FS_Seek>,
    /// fread-эквивалент.
    pub FS_Read: Option<PFN_FS_Read>,
    /// fwrite-эквивалент.
    pub FS_Write: Option<PFN_FS_Write>,
    /// vfprintf-эквивалент.
    pub FS_VPrintf: Option<PFN_FS_VPrintf>,
    /// fgetc-эквивалент.
    pub FS_Getc: Option<PFN_FS_Getc>,
    /// feof-эквивалент.
    pub FS_Eof: Option<PFN_FS_Eof>,
    /// mkdir-эквивалент.
    pub FS_CreatePath: Option<PFN_FS_CreatePath>,
    /// Добавить game-директорию в search path.
    pub FS_AddGameDirectory: Option<PFN_FS_AddGameDirectory>,
    /// Поиск файлов по pattern.
    pub FS_Search: Option<PFN_FS_Search>,
    /// Размер файла по имени.
    pub FS_FileSize: Option<PFN_FS_FileSize>,
    /// Время файла по имени.
    pub FS_FileTime: Option<PFN_FS_FileTime>,
    /// Дисковый путь по относительному.
    pub FS_GetDiskPath: Option<PFN_FS_GetDiskPath>,
    /// Найти файл в search path.
    pub FS_FindFile: Option<PFN_FS_FindFile>,
    /// Все search paths.
    pub FS_GetSearchPaths: Option<PFN_FS_GetSearchPaths>,
    /// Добавить .pak в search path.
    pub FS_AddPack_Fullpath: Option<PFN_FS_AddPack_Fullpath>,
    /// Log spew (вариадический).
    pub Msg: Option<PFN_Msg>,
    /// Memory utils (с filename/fileline из места вызова — как макросы в C).
    pub _Mem_Alloc: Option<PFN_Mem_Alloc>,
    pub _Mem_Free: Option<PFN_Mem_Free>,
}

/// Rust-алиас для [`fs_api_t`].
pub type FsApiT = fs_api_t;

impl Default for fs_api_t {
    /// Пустая таблица: `version = 0` (не [`FS_API_VERSION`]) и все колбэки
    /// `None` (= C `NULL`). Реальный движок должен заполнить все поля.
    fn default() -> Self {
        Self {
            version: 0,
            FS_Open: None,
            FS_Close: None,
            FS_Tell: None,
            FS_Seek: None,
            FS_Read: None,
            FS_Write: None,
            FS_VPrintf: None,
            FS_Getc: None,
            FS_Eof: None,
            FS_CreatePath: None,
            FS_AddGameDirectory: None,
            FS_Search: None,
            FS_FileSize: None,
            FS_FileTime: None,
            FS_GetDiskPath: None,
            FS_FindFile: None,
            FS_GetSearchPaths: None,
            FS_AddPack_Fullpath: None,
            Msg: None,
            _Mem_Alloc: None,
            _Mem_Free: None,
        }
    }
}

/// `typedef int (*pfnFS_GetAPI)(fs_api_t *g_api);` — сигнатура функции,
/// экспортируемой движком под именем [`FS_API_EXPORT`] («FS_GetAPI»).
/// Возвращает 0 при успехе, иначе ошибку. `None` не предусмотрен в C
/// (сам указатель на функцию не бывает NULL-значением поля), поэтому при
/// использовании как поля/переменной лучше обернуть в `Option` снаружи.
pub type pfnFS_GetAPI = unsafe extern "C" fn(*mut fs_api_t) -> c_int;
/// Rust-алиас для [`pfnFS_GetAPI`].
pub type PfnFSGetAPI = pfnFS_GetAPI;
