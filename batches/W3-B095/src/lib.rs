//! Порт `xash3d/loader/registry.c` (532 строки) + `registry.h` (40 строк)
//! — Wine-реестр MPlayer loader: плоский in-memory список значений
//! `HKLM\...` / `HKCU\...`, таблица открытых хэндлов, ленивая инициализация.
//!
//! Логика оригинала:
//! 1. Состояние — глобальный массив `regs[]` плоских записей
//!    `{type, name={{полный путь}}, len, value}` и двусвязный список
//!    хэндлов `handle -> полное имя ключа`. Корни `HKLM`/`HKCU` — записи
//!    типа `DIR` (-25), предустановленные хэндлы `HKEY_LOCAL_MACHINE` /
//!    `HKEY_CURRENT_USER`.
//! 2. Имена строятся конкатенацией `handle_name + "\\" + subkey`
//!    (`build_keyname`), сравнения — точные `strcmp`, без нормализации
//!    регистра/путей; `NULL` subkey/value → `"<default>"`.
//! 3. `generate_handle`: счётчик от 249 (`++zz` → первый 250), пропуск
//!    значений корневых хэндлов.
//! 4. `RegOpenKeyExA` всегда создаёт новый хэндл, даже если ключа нет
//!    (найденный `v` в оригинале не проверяется) — квирк сохранён.
//! 5. `RegCreateKeyExA` при отсутствии записи создаёт DIR-запись со
//!    значением `45708` (4 байта) и `*status = REG_CREATED_NEW_KEY`;
//!    при существующей записи `status` не трогается.
//! 6. `RegQueryValueExA` — с CineForm-хаками (два захардкоженных пути
//!    `HKCU\SOFTWARE\CineForm\DecoderProperties\{Resolution,PixelFormats}`),
//!    копированием `min(len, *count)` байт и `ERROR_MORE_DATA`, когда
//!    буфер мал (`*count` при этом становится требуемой длиной).
//! 7. `RegEnumValueA` поддерживает только `index < 10` и значение по
//!    имени самого хэндла; буфер имени значения не заполняется.
//!    `RegEnumKeyExA` всегда возвращает `ERROR_NO_MORE_ITEMS`.
//!
//! Файловая персистенция — реальный бэкенд [`FileRegistryStorage`]
//! (`std::fs::read`/`write` по пути `localregpathname` из C; дефолт —
//! [`DEFAULT_REG_PATH`]) поверх трейта [`RegistryStorage`] с нейтральными
//! дефолтами. Формат файла (native LE: `i32 count`, далее `i32 type`,
//! `u32 name_len`, имя, `i32 value_len`, значение) — кодек
//! `encode_registry`/`decode_registry`; вся in-memory логика — поверх
//! любого бэкенда, дефолт глобального C-состояния —
//! [`MemoryRegistryStorage`].

#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

// --- dedup: минимальные типы (канон — libc / types.rs мейн-крейта) ---

/// integrator: dedup — C: `long` (LP64 Linux). В мейн-крейте заменить на
/// `libc::c_long`.
pub type Long = i64;

/// integrator: dedup — C: `HKEY` (`void *` в winreg.h), в registry.c
/// кастуется к `long` и хранится как int-хэндл. Порт: `Long`-совместимый
/// скаляр; корневые значения — [`HKEY_CURRENT_USER`]/[`HKEY_LOCAL_MACHINE`].
pub type HKey = i64;

/// integrator: dedup — C: `int` типа значения / `DWORD`-коды ошибок
/// (`REG_DWORD` и т.п. из winnt.h). В мейн-крейте заменить на `libc::c_int`
/// / `u32`-DWORD в местах, где оригинал берёт `LPDWORD`.
pub type RegValueType = i32;

/// integrator: dedup — C: `FILETIME` (winnt.h), в `RegEnumKeyExA` только
/// в сигнатуре (оригинал поле не заполняет — функция всегда возвращает
/// `ERROR_NO_MORE_ITEMS`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FileTime {
    pub low_date_time: u32,
    pub high_date_time: u32,
}

// --- константы из оригинальных заголовков (winreg.h / winerror.h / winnt.h) ---

/// C: `HKEY_CURRENT_USER ((HKEY) 0x80000001)`.
pub const HKEY_CURRENT_USER: HKey = 0x8000_0001;
/// C: `HKEY_LOCAL_MACHINE ((HKEY) 0x80000002)`.
pub const HKEY_LOCAL_MACHINE: HKey = 0x8000_0002;

/// C: `ERROR_SUCCESS 0`.
pub const ERROR_SUCCESS: Long = 0;
/// C: `ERROR_FILE_NOT_FOUND 2`.
pub const ERROR_FILE_NOT_FOUND: Long = 2;
/// C: `ERROR_MORE_DATA 234`.
pub const ERROR_MORE_DATA: Long = 234;
/// C: `ERROR_NO_MORE_ITEMS 259`.
pub const ERROR_NO_MORE_ITEMS: Long = 259;

/// C: `REG_DWORD 4` (winnt.h, он же `REG_DWORD_LITTLE_ENDIAN`).
pub const REG_DWORD: RegValueType = 4;
/// C: `REG_CREATED_NEW_KEY 0x00000001` (winnt.h).
pub const REG_CREATED_NEW_KEY: i32 = 0x0000_0001;
/// C: `REG_OPENED_EXISTING_KEY 0x00000002` (winnt.h) — оригинал не пишет,
/// константа для вызывающих.
pub const REG_OPENED_EXISTING_KEY: i32 = 0x0000_0002;

/// C: `#define DIR -25` — тип записей-«каталогов» (корни и созданные ключи).
pub const DIR: RegValueType = -25;

/// C: `init_registry()` безусловно присваивает
/// `regpathname = "/mnt/data/xash/registry/"` (preset до инициализации
/// при этом игнорируется — квирк оригинала, см. NEEDS).
pub const DEFAULT_REG_PATH: &str = "/mnt/data/xash/registry/";

/// C: `build_keyname` при `subkey == NULL` подставляет `"<default>"`.
pub const DEFAULT_VALUE_NAME: &str = "<default>";

/// C: `RegCreateKeyExA` создаёт DIR-запись со значением
/// `int qw = 45708` длиной 4 байта (native LE).
const DIR_VALUE_MAGIC: i32 = 45708;

/// C: `generate_handle` — `static unsigned int zz = 249; zz++`.
const HANDLE_COUNTER_SEED: HKey = 249;

/// C: CineForm-хак №1 в `RegQueryValueExA`.
pub const CINEFORM_RESOLUTION_PATH: &str =
    "HKCU\\SOFTWARE\\CineForm\\DecoderProperties\\Resolution";
/// C: CineForm-хак №2 в `RegQueryValueExA`.
pub const CINEFORM_PIXEL_FORMATS_PATH: &str =
    "HKCU\\SOFTWARE\\CineForm\\DecoderProperties\\PixelFormats";
/// C: значение хака Resolution (`*data = 1000`, `REG_DWORD`).
pub const CINEFORM_RESOLUTION_VALUE: i32 = 1000;
/// C: значение хака PixelFormats (`*data = 0xffff`, `REG_DWORD`).
pub const CINEFORM_PIXEL_FORMATS_VALUE: i32 = 0xffff;

/// C: `RegEnumValueA` обслуживает только `index < 10`.
pub const ENUM_VALUE_MAX_INDEX: u32 = 10;

// --- записи реестра (C: struct reg_value) ---

/// Одна запись плоского реестра: `{type, name, len, value}` из C;
/// `len` в C хранится отдельно — здесь это `value.len()`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegEntry {
    /// C: `type` (`DIR` для ключей, `REG_*` для значений).
    pub value_type: RegValueType,
    /// C: `name` — полное имя (`HKLM\...` / `HKCU\...`).
    pub name: String,
    /// C: `value`/`len` — сырые байты значения (могут содержать NUL).
    pub value: Vec<u8>,
}

impl RegEntry {
    pub fn new(value_type: RegValueType, name: impl Into<String>, value: Vec<u8>) -> Self {
        RegEntry {
            value_type,
            name: name.into(),
            value,
        }
    }

    /// C: поле `len`.
    pub fn len(&self) -> i32 {
        self.value.len() as i32
    }

    pub fn is_empty(&self) -> bool {
        self.value.is_empty()
    }
}

/// C: `create_registry` — две корневые DIR-записи с пустыми значениями.
pub fn root_entries() -> Vec<RegEntry> {
    vec![
        RegEntry::new(DIR, "HKLM", Vec::new()),
        RegEntry::new(DIR, "HKCU", Vec::new()),
    ]
}

// --- формат файла реестра (C: open_registry/save_registry, native LE) ---
//
// [i32 reg_size]
// на запись: [i32 type][u32 name_len][name bytes][i32 value_len][value bytes]

/// Сериализация в файловый формат оригинала (native LE — на x86/x86_64
/// совпадает с C).
pub fn encode_registry(entries: &[RegEntry]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(entries.len() as i32).to_le_bytes());
    for e in entries {
        out.extend_from_slice(&e.value_type.to_le_bytes());
        out.extend_from_slice(&(e.name.len() as u32).to_le_bytes());
        out.extend_from_slice(e.name.as_bytes());
        out.extend_from_slice(&(e.value.len() as i32).to_le_bytes());
        out.extend_from_slice(&e.value);
    }
    out
}

/// Десериализация файлового формата. Толерантна к усечённому хвосту:
/// неполная запись отбрасывается, прочитанные до неё сохраняются
/// (в C при обрыве оставалась память с недоинициализированными полями —
/// в Rust это единственное осмысленное отклонение).
pub fn decode_registry(data: &[u8]) -> Vec<RegEntry> {
    if data.len() < 4 {
        return Vec::new();
    }
    let count = i32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    if count < 0 {
        return Vec::new();
    }
    let mut entries = Vec::new();
    let mut pos = 4usize;
    for _ in 0..count {
        if pos + 8 > data.len() {
            break;
        }
        let value_type = i32::from_le_bytes([
            data[pos],
            data[pos + 1],
            data[pos + 2],
            data[pos + 3],
        ]);
        let name_len = u32::from_le_bytes([
            data[pos + 4],
            data[pos + 5],
            data[pos + 6],
            data[pos + 7],
        ]) as usize;
        pos += 8;
        if pos + name_len > data.len() {
            break;
        }
        let name = String::from_utf8_lossy(&data[pos..pos + name_len]).into_owned();
        pos += name_len;
        if pos + 4 > data.len() {
            break;
        }
        let value_len = i32::from_le_bytes([
            data[pos],
            data[pos + 1],
            data[pos + 2],
            data[pos + 3],
        ]);
        pos += 4;
        if value_len < 0 || pos + value_len as usize > data.len() {
            break;
        }
        let value = data[pos..pos + value_len as usize].to_vec();
        pos += value_len as usize;
        entries.push(RegEntry::new(value_type, name, value));
    }
    entries
}

// --- хранение файла реестра (трейт + бэкенды: файл / память / нейтральная заглушка) ---

/// Бэкенд реестра: чтение/запись всего файла `localregpathname` байтами
/// (сериализация — `encode_registry`/`decode_registry` вызывающего
/// [`Registry`], бэкенд байты не интерпретирует).
///
/// Дефолтные тела нейтральны и не паникуют: `read_all` → `None`
/// (как `fd == -1` в C: файла нет → `create_registry()`), `write_all` →
/// no-op. Реальные бэкенды: [`FileRegistryStorage`],
/// [`MemoryRegistryStorage`]; пустая реализация на дефолтах —
/// [`StubRegistryStorage`].
pub trait RegistryStorage {
    /// C: `open(localregpathname, O_RDONLY)`; `None` ≈ `fd == -1`
    /// (файла нет → `create_registry()`), `Some(bytes)` — содержимое.
    fn read_all(&mut self) -> Option<Vec<u8>> {
        None
    }

    /// C: `open(localregpathname, O_WRONLY|O_CREAT, 00666)` + `write`
    /// всего сериализованного реестра (ошибка открытия в C — только
    /// `printf`, без изменения состояния; здесь — молча игнорируется).
    fn write_all(&mut self, _data: &[u8]) {}
}

/// Бэкенд-заглушка: пустая реализация на нейтральных дефолтах трейта —
/// `read_all` всегда `None` (реестр стартует с корней `create_registry`),
/// `write_all` выбрасывает байты. Никакой персистенции и никаких паник:
/// удобна вызывающим, которым нужен только in-memory список записей.
pub struct StubRegistryStorage;

impl RegistryStorage for StubRegistryStorage {}

/// Файловый бэкенд реестра: весь файл по пути `localregpathname`.
///
/// C-логика путей (`registry.c`): `init_registry` безусловно ставит
/// `regpathname = "/mnt/data/xash/registry/"` ([`DEFAULT_REG_PATH`]) и
/// `localregpathname = regpathname`; `open_registry` открывает его
/// `O_RDONLY` (`fd == -1` → `create_registry`), `save_registry` —
/// `O_WRONLY|O_CREAT, 00666`. Здесь то же поверх `std::fs`:
///
/// * путь по умолчанию ([`FileRegistryStorage::default_path`]) —
///   [`DEFAULT_REG_PATH`] без изменений; для IO завершающие `/`
///   (`effective_path`: C-путь — «директорийное» написание файла,
///   `open(O_CREAT)` с trailing slash обычный файл не создаст) срезаются;
/// * `read_all` = `fs::read` → `Ok`/`None` при любой ошибке (нет файла,
///   нет прав — как `fd == -1`);
/// * `write_all` = `fs::write` (создание с правами по умолчанию = 0666
///   с umask, перезапись целиком — усечение; в C `O_TRUNC` не было, но
///   декодер читает ровно `count` записей из заголовка, хвост не виден);
///   родительский каталог при необходимости создаётся (`create_dir_all`) —
///   в C на этом месте был только `printf` об ошибке. Ошибка записи
///   молча игнорируется, как `printf`-ветка в C (трейт возвращает `()`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRegistryStorage {
    path: PathBuf,
}

/// Короткий алиас файлового бэкенда.
pub type FileStorage = FileRegistryStorage;

impl FileRegistryStorage {
    /// Бэкенд на произвольном пути файла реестра (например, временный
    /// путь в тестах или путь из `set_regpathname`-совместимой настройки
    /// вызывающего).
    pub fn new(path: impl AsRef<Path>) -> Self {
        FileRegistryStorage {
            path: path.as_ref().to_path_buf(),
        }
    }

    /// Алиас конструктора [`FileRegistryStorage::new`].
    pub fn with_path(path: impl AsRef<Path>) -> Self {
        Self::new(path)
    }

    /// C-путь по умолчанию: `init_registry` ставит
    /// `regpathname = "/mnt/data/xash/registry/"` безусловно.
    pub fn default_path() -> PathBuf {
        PathBuf::from(DEFAULT_REG_PATH)
    }

    /// Путь как задан (без нормализации; дефолт — [`DEFAULT_REG_PATH`]).
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Путь для фактического IO: у UTF-8 путей срезаются завершающие
    /// `/` (кроме корня), иначе `fs::write` по [`DEFAULT_REG_PATH`]
    /// упирался бы в «каталог» вместо файла.
    fn effective_path(&self) -> PathBuf {
        match self.path.to_str() {
            Some(s) => {
                let trimmed = s.trim_end_matches('/');
                if trimmed.is_empty() {
                    PathBuf::from("/")
                } else {
                    PathBuf::from(trimmed)
                }
            }
            None => self.path.clone(),
        }
    }
}

impl Default for FileRegistryStorage {
    fn default() -> Self {
        FileRegistryStorage {
            path: Self::default_path(),
        }
    }
}

impl RegistryStorage for FileRegistryStorage {
    fn read_all(&mut self) -> Option<Vec<u8>> {
        std::fs::read(self.effective_path()).ok()
    }

    fn write_all(&mut self, data: &[u8]) {
        let path = self.effective_path();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        let _ = std::fs::write(&path, data);
    }
}

/// In-memory бэкенд: байты файла хранятся в памяти. Реальная (не файловая)
/// реализация трейта — используется тестами, глобальным C-состоянием и
/// как дефолт для вызывающих, которым персистенция не нужна.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemoryRegistryStorage {
    data: Option<Vec<u8>>,
}

impl MemoryRegistryStorage {
    pub fn new() -> Self {
        MemoryRegistryStorage { data: None }
    }

    pub fn from_bytes(data: Option<Vec<u8>>) -> Self {
        MemoryRegistryStorage { data }
    }

    pub fn as_bytes(&self) -> Option<&[u8]> {
        self.data.as_deref()
    }

    pub fn into_bytes(self) -> Option<Vec<u8>> {
        self.data
    }
}

impl RegistryStorage for MemoryRegistryStorage {
    fn read_all(&mut self) -> Option<Vec<u8>> {
        self.data.clone()
    }

    fn write_all(&mut self, data: &[u8]) {
        self.data = Some(data.to_vec());
    }
}

// --- реестр (C: статики regs/head + функции) ---

/// In-memory Wine-реестр поверх бэкенда хранения. Хэндлы — плоская
/// таблица `HKey -> полное имя` (в C — двусвязный список `reg_handle_t`,
/// порядок обхода ни на что не влияет, кроме `find_handle`).
pub struct Registry<S: RegistryStorage> {
    storage: S,
    /// C: `static struct reg_value *regs` + `reg_size`.
    entries: Vec<RegEntry>,
    /// C: список `reg_handle_t` (`head`).
    handles: HashMap<HKey, String>,
    /// C: `generate_handle` — `static unsigned int zz = 249`.
    /// Не сбрасывается `free_registry` (в C статика переживает освобождение).
    next_handle: HKey,
    /// C: `regs == NULL` ⟺ не инициализировано (ленивая init в каждом API).
    initialized: bool,
    /// C: `regpathname`/`localregpathname`. `init_registry` безусловно
    /// ставит [`DEFAULT_REG_PATH`] — квирк оригинала.
    pathname: String,
}

impl<S: RegistryStorage> Registry<S> {
    /// C: `init_registry` — открыть файл (или создать при отсутствии) и
    /// вставить корневые хэндлы `HKLM`/`HKCU`. На нейтральных дефолтах
    /// трейта ([`StubRegistryStorage`]) `read_all` → `None`, т.е. сразу
    /// `create_registry` (корни + no-op save) — без паник.
    pub fn init(storage: S) -> Self {
        let mut registry = Registry {
            storage,
            entries: Vec::new(),
            handles: HashMap::new(),
            next_handle: HANDLE_COUNTER_SEED,
            initialized: false,
            pathname: String::new(),
        };
        registry.ensure_init();
        registry
    }

    /// Доступ к бэкенду хранения (интегратор может достать записанные байты).
    pub fn storage(&self) -> &S {
        &self.storage
    }

    pub fn storage_mut(&mut self) -> &mut S {
        &mut self.storage
    }

    /// Текущий путь реестра (всегда [`DEFAULT_REG_PATH`] после init).
    pub fn pathname(&self) -> &str {
        &self.pathname
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Все записи в порядке списка (C: `regs[0..reg_size]`).
    pub fn entries(&self) -> &[RegEntry] {
        &self.entries
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// Полное имя хэндла, если открыт (C: `find_handle`).
    pub fn handle_name(&self, key: HKey) -> Option<&str> {
        self.handles.get(&key).map(String::as_str)
    }

    /// C: ленивая инициализация в начале каждого API-вызова
    /// (`if (!regs) init_registry()`).
    fn ensure_init(&mut self) {
        if !self.initialized {
            self.load_or_create();
        }
    }

    /// C: `open_registry` + `insert_handle` корней; при отсутствии файла —
    /// `create_registry` (корни + `save_registry`).
    fn load_or_create(&mut self) {
        // Квирк C: init_registry перезаписывает regpathname безусловно.
        self.pathname = DEFAULT_REG_PATH.to_string();
        match self.storage.read_all() {
            Some(bytes) => {
                self.entries = decode_registry(&bytes);
            }
            None => {
                // C: create_registry() — корни и немедленный save.
                self.entries = root_entries();
                self.write_storage();
            }
        }
        self.handles.clear();
        self.insert_handle(HKEY_LOCAL_MACHINE, "HKLM");
        self.insert_handle(HKEY_CURRENT_USER, "HKCU");
        self.initialized = true;
    }

    /// Запись текущего состояния в бэкенд (C: тело `save_registry` после
    /// проверки `regs`).
    fn write_storage(&mut self) {
        let data = encode_registry(&self.entries);
        self.storage.write_all(&data);
    }

    /// C: `save_registry` — при неинициализированном реестре сначала init.
    pub fn save_registry(&mut self) {
        self.ensure_init();
        self.write_storage();
    }

    /// C: `free_registry` — освободить хэндлы и записи, сбросить состояние
    /// (`regs = NULL`, `head = 0`); следующий вызов снова лениво init-ится
    /// из бэкенда. Счётчик хэндлов не сбрасывается (C-статика `zz`).
    pub fn free_registry(&mut self) {
        self.handles.clear();
        self.entries.clear();
        self.initialized = false;
        self.pathname.clear();
    }

    /// C: `find_handle`.
    fn find_handle_name(&self, key: HKey) -> Option<&str> {
        self.handles.get(&key).map(String::as_str)
    }

    /// C: `find_value_by_name` — точное сравнение полного имени.
    fn find_value_index(&self, name: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.name == name)
    }

    /// C: `generate_handle` — `zz++`, пропуск корневых хэндлов.
    fn generate_handle(&mut self) -> HKey {
        loop {
            self.next_handle += 1;
            if self.next_handle != HKEY_LOCAL_MACHINE
                && self.next_handle != HKEY_CURRENT_USER
            {
                return self.next_handle;
            }
        }
    }

    /// C: `insert_handle`.
    fn insert_handle(&mut self, handle: HKey, name: &str) -> HKey {
        self.handles.insert(handle, name.to_string());
        handle
    }

    /// C: `build_keyname` — `handle_name + "\\" + subkey`, `None` →
    /// `"<default>"`; неизвестный хэндл → `None`.
    fn build_keyname(&self, key: HKey, subkey: Option<&str>) -> Option<String> {
        let base = self.find_handle_name(key)?;
        let sub = subkey.unwrap_or(DEFAULT_VALUE_NAME);
        let mut full = String::with_capacity(base.len() + 1 + sub.len());
        full.push_str(base);
        full.push('\\');
        full.push_str(sub);
        Some(full)
    }

    /// C: `insert_reg_value` — создать запись или заменить существующую,
    /// затем `save_registry`. Возвращает индекс записи; `None` при
    /// невалидном хэндле. (В C при `regs == NULL` сначала создавался
    /// реестр; здесь `ensure_init` вызывается вызывающими методами.)
    fn insert_reg_value(
        &mut self,
        key: HKey,
        name: Option<&str>,
        value_type: RegValueType,
        value: &[u8],
    ) -> Option<usize> {
        let fullname = self.build_keyname(key, name)?;
        match self.find_value_index(&fullname) {
            Some(idx) => {
                let entry = &mut self.entries[idx];
                entry.value_type = value_type;
                entry.value = value.to_vec();
                entry.name = fullname;
                self.write_storage();
                Some(idx)
            }
            None => {
                self.entries
                    .push(RegEntry::new(value_type, fullname, value.to_vec()));
                let idx = self.entries.len() - 1;
                self.write_storage();
                Some(idx)
            }
        }
    }

    /// C: `RegOpenKeyExA(key, subkey, reserved, access, &newkey)`.
    /// Всегда создаёт новый хэндл (даже для несуществующего ключа —
    /// найденная запись в оригинале не проверяется); `reserved`/`access`
    /// игнорируются. Возвращает `(код, новый хэндл)`: `0`+хэндл при
    /// успехе, `-1` при невалидном родительском хэндле.
    pub fn reg_open_key_ex(
        &mut self,
        key: HKey,
        subkey: Option<&str>,
    ) -> (Long, Option<HKey>) {
        self.ensure_init();
        let fullname = match self.build_keyname(key, subkey) {
            Some(f) => f,
            None => return (-1, None),
        };
        // Квирк C: find_value_by_name(fullname) выполняется, результат
        // не используется — открытие несуществующего ключа успешно.
        let _ = self.find_value_index(&fullname);
        let handle = self.generate_handle();
        self.insert_handle(handle, &fullname);
        (0, Some(handle))
    }

    /// C: `RegCloseKey(key)` — всегда `0`; корни и неизвестные хэндлы —
    /// no-op, известный хэндл удаляется из таблицы.
    pub fn reg_close_key(&mut self, key: HKey) -> Long {
        self.ensure_init();
        if key == HKEY_LOCAL_MACHINE || key == HKEY_CURRENT_USER {
            return 0;
        }
        self.handles.remove(&key);
        0
    }

    /// C: `RegCreateKeyExA(key, name, ..., &newkey, &status)`.
    /// При отсутствии записи создаёт DIR-запись (значение — 4 байта
    /// `45708` LE) и возвращает `status = Some(REG_CREATED_NEW_KEY)`;
    /// при существующей — `status = None` (в C поле не трогается).
    /// Хэндл создаётся всегда. Возвращает `(код, хэндл, статус)`:
    /// невалидный родительский хэндл → `(1, None, None)`.
    pub fn reg_create_key_ex(
        &mut self,
        key: HKey,
        name: Option<&str>,
    ) -> (Long, Option<HKey>, Option<i32>) {
        self.ensure_init();
        let fullname = match self.build_keyname(key, name) {
            Some(f) => f,
            None => return (1, None, None),
        };
        let mut status = None;
        if self.find_value_index(&fullname).is_none() {
            let created = self.insert_reg_value(
                key,
                name,
                DIR,
                &DIR_VALUE_MAGIC.to_le_bytes(),
            );
            if created.is_some() {
                status = Some(REG_CREATED_NEW_KEY);
            }
        }
        let handle = self.generate_handle();
        self.insert_handle(handle, &fullname);
        (0, Some(handle), status)
    }

    /// C: `RegSetValueExA(key, name, reserved, type, data, size)`.
    /// `reserved` (параметр `v1` оригинала) не используется; тип —
    /// параметр `v2`. Невалидный хэндл → `1`, иначе `0` (результат
    /// вставки оригинал игнорирует).
    pub fn reg_set_value_ex(
        &mut self,
        key: HKey,
        name: Option<&str>,
        value_type: RegValueType,
        data: &[u8],
    ) -> Long {
        self.ensure_init();
        if self.build_keyname(key, name).is_none() {
            return 1;
        }
        let _ = self.insert_reg_value(key, name, value_type, data);
        0
    }

    /// C: `RegQueryValueExA(key, value, reserved, &type, data, &count)`
    /// (по контракту оригинала `data`/`count` — `int*`; порт работает с
    /// байт-буфером и `*count` = ёмкость на входе, требуемая длина на
    /// выходе — как в C).
    ///
    /// * невалидный хэндл → `1`;
    /// * значение найдено: копируется `min(len, ёмкость)`, `type` (если
    ///   задан) и `count` (если задан) = длина значения; буфер мал →
    ///   [`ERROR_MORE_DATA`], иначе [`ERROR_SUCCESS`];
    /// * не найдено: CineForm-хаки (см. константы путей), иначе
    ///   [`ERROR_FILE_NOT_FOUND`].
    ///
    /// Отклонение от C-UB: `count = None` трактуется как ёмкость 0
    /// (оригинал разыменовывает `*count` безусловно).
    pub fn reg_query_value_ex(
        &mut self,
        key: HKey,
        value: Option<&str>,
        value_type: Option<&mut RegValueType>,
        data: Option<&mut [u8]>,
        count: Option<&mut i32>,
    ) -> Long {
        self.ensure_init();
        let fullname = match self.build_keyname(key, value) {
            Some(f) => f,
            None => return 1,
        };
        match self.find_value_index(&fullname) {
            Some(idx) => {
                let entry_type = self.entries[idx].value_type;
                let entry_len = self.entries[idx].value.len();
                let capacity = match &count {
                    Some(c) => (**c).max(0) as usize,
                    None => 0,
                };
                if let Some(t) = value_type {
                    *t = entry_type;
                }
                if let Some(buf) = data {
                    let n = entry_len.min(capacity).min(buf.len());
                    buf[..n].copy_from_slice(&self.entries[idx].value[..n]);
                }
                if let Some(c) = count {
                    *c = entry_len as i32;
                }
                if capacity < entry_len {
                    ERROR_MORE_DATA
                } else {
                    ERROR_SUCCESS
                }
            }
            None => {
                // CineForm-хаки оригинала: *data пишется как int (4 байта),
                // count не проверяется.
                let hack_value = if fullname == CINEFORM_RESOLUTION_PATH {
                    Some(CINEFORM_RESOLUTION_VALUE)
                } else if fullname == CINEFORM_PIXEL_FORMATS_PATH {
                    Some(CINEFORM_PIXEL_FORMATS_VALUE)
                } else {
                    None
                };
                match hack_value {
                    Some(v) => {
                        if let Some(t) = value_type {
                            *t = REG_DWORD;
                        }
                        if let Some(buf) = data {
                            let bytes = v.to_le_bytes();
                            let n = bytes.len().min(buf.len());
                            buf[..n].copy_from_slice(&bytes[..n]);
                        }
                        if let Some(c) = count {
                            *c = std::mem::size_of::<i32>() as i32;
                        }
                        ERROR_SUCCESS
                    }
                    None => ERROR_FILE_NOT_FOUND,
                }
            }
        }
    }

    /// C: `RegEnumValueA(hkey, index, value, &val_count, reserved, &type,
    /// data, &count)` — буфер имени значения в оригинале не заполняется,
    /// поэтому здесь не параметризован.
    ///
    /// Поддерживается только `index < 10`: возвращается значение записи,
    /// чьё полное имя равно имени хэндла. Копирование —
    /// `min(len, ёмкость)`; в отличие от Query, `*count` обновляется
    /// только если буфер был мал (квирк оригинала). Иначе —
    /// [`ERROR_NO_MORE_ITEMS`].
    pub fn reg_enum_value_a(
        &mut self,
        hkey: HKey,
        index: u32,
        value_type: Option<&mut RegValueType>,
        data: Option<&mut [u8]>,
        count: Option<&mut i32>,
    ) -> Long {
        self.ensure_init();
        if index >= ENUM_VALUE_MAX_INDEX {
            return ERROR_NO_MORE_ITEMS;
        }
        let handle_name = match self.find_handle_name(hkey) {
            Some(n) => n.to_string(),
            None => return ERROR_NO_MORE_ITEMS,
        };
        let idx = match self.find_value_index(&handle_name) {
            Some(i) => i,
            None => return ERROR_NO_MORE_ITEMS,
        };
        let entry_len = self.entries[idx].value.len();
        let entry_type = self.entries[idx].value_type;
        let capacity = match &count {
            Some(c) => (**c).max(0) as usize,
            None => 0,
        };
        if let Some(buf) = data {
            let n = entry_len.min(capacity).min(buf.len());
            buf[..n].copy_from_slice(&self.entries[idx].value[..n]);
        }
        // Квирк C: *count пишется только когда буфер оказался мал.
        if capacity < entry_len {
            if let Some(c) = count {
                *c = entry_len as i32;
            }
        }
        if let Some(t) = value_type {
            *t = entry_type;
        }
        0
    }

    /// C: `RegEnumKeyExA(...)` — тело оригинала: безусловный
    /// `ERROR_NO_MORE_ITEMS`. Параметры в сигнатуре сохранены на уровне
    /// extern-обёртки; здесь — только код.
    pub fn reg_enum_key_ex(&mut self) -> Long {
        ERROR_NO_MORE_ITEMS
    }
}

impl Registry<MemoryRegistryStorage> {
    /// Пустой in-memory реестр: файлов нет, поэтому `create_registry`
    /// (корни `HKLM`/`HKCU` + save в память) — как первый запуск C.
    pub fn new_memory() -> Self {
        Registry::init(MemoryRegistryStorage::new())
    }
}

impl Registry<FileRegistryStorage> {
    /// Файловый реестр по пути вызывающего: отсутствующий файл →
    /// `create_registry` + немедленная запись корней на диск (C:
    /// `open(O_RDONLY) == -1` → `create_registry` → `save_registry`);
    /// существующий → `decode_registry` его байтов.
    pub fn new_file(path: impl AsRef<Path>) -> Self {
        Registry::init(FileRegistryStorage::new(path))
    }

    /// Файловый реестр по C-пути по умолчанию ([`DEFAULT_REG_PATH`],
    /// C: `localregpathname = "/mnt/data/xash/registry/"`).
    pub fn new_file_default() -> Self {
        Registry::init(FileRegistryStorage::default())
    }
}

// --- глобальное C-состояние (extern "C" обёртки) ---

struct GlobalState {
    registry: Option<Registry<MemoryRegistryStorage>>,
    /// C: глобальная `char *regpathname` (init безусловно перезаписывает
    /// её значением [`DEFAULT_REG_PATH`] — квирк оригинала).
    pathname: String,
}

impl GlobalState {
    fn new() -> Self {
        GlobalState {
            registry: None,
            pathname: String::new(),
        }
    }

    fn registry(&mut self) -> &mut Registry<MemoryRegistryStorage> {
        if self.registry.is_none() {
            self.pathname = DEFAULT_REG_PATH.to_string();
            self.registry = Some(Registry::new_memory());
        }
        self.registry.as_mut().expect("registry just initialized")
    }
}

fn global_state() -> &'static Mutex<GlobalState> {
    static GLOBAL: OnceLock<Mutex<GlobalState>> = OnceLock::new();
    GLOBAL.get_or_init(|| Mutex::new(GlobalState::new()))
}

fn with_global<R>(f: impl FnOnce(&mut Registry<MemoryRegistryStorage>) -> R) -> R {
    let mut guard = global_state().lock().expect("registry global poisoned");
    f(guard.registry())
}

/// Установить глобальный `regpathname` (C: публичная переменная,
/// «can be set before init_registry()»). Квирк оригинала: init
/// безусловно перезаписывает значение на [`DEFAULT_REG_PATH`].
pub fn set_regpathname(path: &str) {
    let mut guard = global_state().lock().expect("registry global poisoned");
    guard.pathname = path.to_string();
}

/// Текущий глобальный `regpathname`.
pub fn regpathname_global() -> String {
    let guard = global_state().lock().expect("registry global poisoned");
    guard.pathname.clone()
}

/// C-строка → `Option<String>` (`NULL` → `None`, не-UTF8 → lossy).
///
/// # Safety
/// `ptr` — либо null, либо валидный NUL-терминированный C-строковый указатель.
unsafe fn cstr_option(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        None
    } else {
        Some(unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned())
    }
}

/// C: `void free_registry(void)` — освободить глобальный реестр
/// (следующий вызов API лениво переинициализирует из хранилища).
#[no_mangle]
pub extern "C" fn free_registry() {
    let mut guard = global_state().lock().expect("registry global poisoned");
    guard.registry = None;
}

/// C: `RegOpenKeyExA` (registry.h). `newkey = NULL` в оригинале —
/// разыменование (UB); порт при `NULL` просто пропускает запись.
///
/// # Safety
/// Указатели: `subkey` — null или C-строка; `newkey` — null или валидный `int*`.
#[no_mangle]
pub unsafe extern "C" fn RegOpenKeyExA(
    key: Long,
    subkey: *const c_char,
    _reserved: Long,
    _access: Long,
    newkey: *mut c_int,
) -> Long {
    let sub = unsafe { cstr_option(subkey) };
    let (code, handle) = with_global(|r| r.reg_open_key_ex(key, sub.as_deref()));
    if !newkey.is_null() {
        if let Some(h) = handle {
            unsafe { *newkey = h as c_int };
        }
    }
    code
}

/// C: `RegCloseKey` (registry.h).
#[no_mangle]
pub extern "C" fn RegCloseKey(key: Long) -> Long {
    with_global(|r| r.reg_close_key(key))
}

/// C: `RegQueryValueExA` (registry.h) — `data` буфер байт размером
/// `*count` (в C это `int*`, копируется `min(len, *count)` байт).
/// `count = NULL` в оригинале — UB (`*count` читается безусловно);
/// порт трактует как ёмкость 0.
///
/// # Safety
/// Указатели: `value` — null или C-строка; `type`/`count` — null или
/// валидные `int*`; `data` — null или буфер не меньше `*count` байт.
#[no_mangle]
pub unsafe extern "C" fn RegQueryValueExA(
    key: Long,
    value: *const c_char,
    _reserved: *mut c_int,
    value_type: *mut c_int,
    data: *mut c_int,
    count: *mut c_int,
) -> Long {
    let val = unsafe { cstr_option(value) };
    let type_out = unsafe { value_type.as_mut() };
    let count_out = unsafe { count.as_mut() };
    let data_slice: Option<&mut [u8]> = if data.is_null() {
        None
    } else {
        let cap = match &count_out {
            Some(c) => (**c).max(0) as usize,
            None => 0,
        };
        Some(unsafe { std::slice::from_raw_parts_mut(data.cast::<u8>(), cap) })
    };
    with_global(|r| {
        r.reg_query_value_ex(key, val.as_deref(), type_out, data_slice, count_out)
    })
}

/// C: `RegCreateKeyExA` (registry.h). `status` пишется только при
/// создании нового ключа (как в оригинале); `NULL` указатели пропускаются.
///
/// # Safety
/// Указатели: `name` — null или C-строка; `classs`/`sec_attr` не
/// используются оригиналом; `newkey`/`status` — null или валидные `int*`.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn RegCreateKeyExA(
    key: Long,
    name: *const c_char,
    _reserved: Long,
    _classs: *mut c_void,
    _options: Long,
    _security: Long,
    _sec_attr: *mut c_void,
    newkey: *mut c_int,
    status: *mut c_int,
) -> Long {
    let name_s = unsafe { cstr_option(name) };
    let (code, handle, st) =
        with_global(|r| r.reg_create_key_ex(key, name_s.as_deref()));
    if !newkey.is_null() {
        if let Some(h) = handle {
            unsafe { *newkey = h as c_int };
        }
    }
    if !status.is_null() {
        if let Some(s) = st {
            unsafe { *status = s };
        }
    }
    code
}

/// C: `RegSetValueExA` (registry.h). `size < 0`/`data = NULL` →
/// пустые данные (в C — UB/чтение `*(const int*)data` в TRACE).
///
/// # Safety
/// Указатели: `name` — null или C-строка; `data` — null или буфер из
/// `size` байт.
#[no_mangle]
pub unsafe extern "C" fn RegSetValueExA(
    key: Long,
    name: *const c_char,
    _reserved: Long,
    value_type: Long,
    data: *const c_void,
    size: Long,
) -> Long {
    let name_s = unsafe { cstr_option(name) };
    let bytes: &[u8] = if data.is_null() || size <= 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(data.cast::<u8>(), size as usize) }
    };
    with_global(|r| r.reg_set_value_ex(key, name_s.as_deref(), value_type as i32, bytes))
}

/// C: `RegEnumValueA` (registry.h, только при `MPLAYER_WINERROR_H`).
/// Буферы имени значения (`value`/`val_count`) и `reserved` оригинал не
/// трогает; `type`/`count` — `LPDWORD`, конвертируются через временный `i32`.
///
/// # Safety
/// Указатели: `type`/`count` — null или валидные `u32*`; `data` — null
/// или буфер не меньше `*count` байт.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn RegEnumValueA(
    hkey: HKey,
    index: u32,
    _value: *mut c_char,
    _val_count: *mut u32,
    _reserved: *mut u32,
    value_type: *mut u32,
    data: *mut u8,
    count: *mut u32,
) -> Long {
    let mut type_tmp: i32 = 0;
    let mut count_tmp: i32 = if count.is_null() {
        0
    } else {
        unsafe { *count as i32 }
    };
    // Ёмкость для data_slice вычисляется до создания &mut-заимствований
    // type_tmp/count_tmp (иначе E0503: count_tmp уже заимствован для count_arg).
    let cap = count_tmp.max(0) as usize;
    let type_arg = if value_type.is_null() {
        None
    } else {
        Some(&mut type_tmp)
    };
    let count_arg = if count.is_null() {
        None
    } else {
        Some(&mut count_tmp)
    };
    let data_slice: Option<&mut [u8]> = if data.is_null() {
        None
    } else {
        Some(unsafe { std::slice::from_raw_parts_mut(data, cap) })
    };
    let code = with_global(|r| r.reg_enum_value_a(hkey, index, type_arg, data_slice, count_arg));
    if !value_type.is_null() {
        unsafe { *value_type = type_tmp as u32 };
    }
    if !count.is_null() {
        unsafe { *count = count_tmp as u32 };
    }
    code
}

/// C: `RegEnumKeyExA` (registry.h, только при `MPLAYER_WINERROR_H`) —
/// оригинал безусловно возвращает `ERROR_NO_MORE_ITEMS`.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub extern "C" fn RegEnumKeyExA(
    _hkey: HKey,
    _index: u32,
    _name: *mut c_char,
    _name_len: *mut u32,
    _reserved: *mut u32,
    _class: *mut c_char,
    _class_len: *mut u32,
    _last_write_time: *mut FileTime,
) -> Long {
    ERROR_NO_MORE_ITEMS
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    fn mem() -> Registry<MemoryRegistryStorage> {
        Registry::new_memory()
    }

    /// Открыть/--создать путь под HKCU одним вызовом и вернуть хэндл.
    /// (RelOpen в C не требует существования ключа — один вызов.)
    fn open_hkcu(r: &mut Registry<MemoryRegistryStorage>, sub: &str) -> HKey {
        let (code, h) = r.reg_open_key_ex(HKEY_CURRENT_USER, Some(sub));
        assert_eq!(code, 0);
        h.expect("handle")
    }

    #[test]
    fn init_creates_root_dir_entries_and_handles() {
        let r = mem();
        assert!(r.is_initialized());
        assert_eq!(r.entry_count(), 2);
        assert_eq!(r.entries()[0].name, "HKLM");
        assert_eq!(r.entries()[1].name, "HKCU");
        assert_eq!(r.entries()[0].value_type, DIR);
        assert_eq!(r.entries()[1].value_type, DIR);
        assert_eq!(r.entries()[0].len(), 0);
        assert_eq!(r.handle_name(HKEY_LOCAL_MACHINE), Some("HKLM"));
        assert_eq!(r.handle_name(HKEY_CURRENT_USER), Some("HKCU"));
        assert_eq!(r.pathname(), DEFAULT_REG_PATH);
    }

    #[test]
    fn create_key_new_status_and_dir_magic_value() {
        let mut r = mem();
        let (code, h, status) =
            r.reg_create_key_ex(HKEY_CURRENT_USER, Some("SOFTWARE\\Test"));
        assert_eq!(code, 0);
        assert_eq!(status, Some(REG_CREATED_NEW_KEY));
        let h = h.expect("handle");
        // handle_name: полное имя под HKCU.
        assert_eq!(r.handle_name(h), Some("HKCU\\SOFTWARE\\Test"));
        // DIR-запись создана со значением 45708 (4 байта LE).
        let idx = r
            .find_value_index("HKCU\\SOFTWARE\\Test")
            .expect("dir entry");
        assert_eq!(r.entries()[idx].value_type, DIR);
        assert_eq!(r.entries()[idx].value, DIR_VALUE_MAGIC.to_le_bytes().to_vec());

        // Повторное создание существующего: статус не выставляется (None).
        let (code2, h2, status2) =
            r.reg_create_key_ex(HKEY_CURRENT_USER, Some("SOFTWARE\\Test"));
        assert_eq!(code2, 0);
        assert_eq!(status2, None);
        // Но новый хэндл выдан всегда и отличается от первого.
        let h2 = h2.expect("handle2");
        assert_ne!(h, h2);
    }

    #[test]
    fn open_nonexistent_key_still_succeeds_quirk() {
        let mut r = mem();
        // Ключа нет в записях — оригинал всё равно открывает (v не проверяется).
        let h = open_hkcu(&mut r, "SOFTWARE\\DoesNotExist");
        assert_eq!(r.handle_name(h), Some("HKCU\\SOFTWARE\\DoesNotExist"));
        assert!(r.find_value_index("HKCU\\SOFTWARE\\DoesNotExist").is_none());
        // Запись можно создать через этот хэндл (имя строится от него).
        assert_eq!(
            r.reg_set_value_ex(h, Some("Val"), REG_DWORD, &7i32.to_le_bytes()),
            0
        );
        let idx = r
            .find_value_index("HKCU\\SOFTWARE\\DoesNotExist\\Val")
            .expect("value entry");
        assert_eq!(r.entries()[idx].value, 7i32.to_le_bytes().to_vec());
    }

    #[test]
    fn set_and_query_roundtrip_and_replace() {
        let mut r = mem();
        let (code, h, _) = r.reg_create_key_ex(HKEY_LOCAL_MACHINE, Some("Software\\App"));
        assert_eq!(code, 0);
        let h = h.expect("handle");

        assert_eq!(
            r.reg_set_value_ex(h, Some("Name"), 1 /* REG_SZ */, b"hello\0"),
            0
        );
        let entries_before = r.entry_count();

        let mut typ: i32 = -1;
        let mut buf = [0u8; 16];
        let mut count: i32 = buf.len() as i32;
        let code = r.reg_query_value_ex(
            h,
            Some("Name"),
            Some(&mut typ),
            Some(&mut buf[..]),
            Some(&mut count),
        );
        assert_eq!(code, ERROR_SUCCESS);
        assert_eq!(typ, 1);
        assert_eq!(count, 6);
        assert_eq!(&buf[..6], b"hello\0");

        // Замена тем же именем: записей не прибавляется, данные новые.
        assert_eq!(r.reg_set_value_ex(h, Some("Name"), 1, b"bye\0"), 0);
        assert_eq!(r.entry_count(), entries_before);
        let mut count2: i32 = buf.len() as i32;
        let code = r.reg_query_value_ex(
            h,
            Some("Name"),
            None,
            Some(&mut buf[..]),
            Some(&mut count2),
        );
        assert_eq!(code, ERROR_SUCCESS);
        assert_eq!(count2, 4);
        assert_eq!(&buf[..4], b"bye\0");
    }

    #[test]
    fn query_more_data_partial_copy_and_required_len() {
        let mut r = mem();
        let h = open_hkcu(&mut r, "SOFTWARE");
        assert_eq!(r.reg_set_value_ex(h, Some("Big"), REG_DWORD, &[1, 2, 3, 4, 5, 6]), 0);

        let mut buf = [0u8; 2];
        let mut count: i32 = 2;
        let code = r.reg_query_value_ex(
            h,
            Some("Big"),
            None,
            Some(&mut buf[..]),
            Some(&mut count),
        );
        assert_eq!(code, ERROR_MORE_DATA);
        assert_eq!(count, 6); // требуемая длина
        assert_eq!(buf, [1, 2]); // скопирован префикс

        // Ровно по размеру — SUCCESS.
        let mut buf2 = [0u8; 6];
        let mut count2: i32 = 6;
        let code = r.reg_query_value_ex(
            h,
            Some("Big"),
            None,
            Some(&mut buf2[..]),
            Some(&mut count2),
        );
        assert_eq!(code, ERROR_SUCCESS);
        assert_eq!(buf2, [1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn query_missing_and_invalid_handle() {
        let mut r = mem();
        let mut buf = [0u8; 8];
        let mut count: i32 = 8;
        // Значение отсутствует.
        let code = r.reg_query_value_ex(
            HKEY_CURRENT_USER,
            Some("Nope"),
            None,
            Some(&mut buf[..]),
            Some(&mut count),
        );
        assert_eq!(code, ERROR_FILE_NOT_FOUND);
        assert_eq!(count, 8); // не тронут

        // Невалидный хэндл: build_keyname не находит.
        let code = r.reg_query_value_ex(
            0x1234_5678,
            Some("X"),
            None,
            Some(&mut buf[..]),
            Some(&mut count),
        );
        assert_eq!(code, 1);
        assert_eq!(r.reg_set_value_ex(0x1234_5678, Some("X"), REG_DWORD, &[]), 1);
        let (code, h) = r.reg_open_key_ex(0x1234_5678, Some("X"));
        assert_eq!((code, h), (-1, None));
        let (code, h, st) = r.reg_create_key_ex(0x1234_5678, Some("X"));
        assert_eq!((code, h, st), (1, None, None));
    }

    #[test]
    fn cineform_hack_paths() {
        let mut r = mem();
        let h = open_hkcu(&mut r, "SOFTWARE\\CineForm\\DecoderProperties");

        let mut typ: i32 = -1;
        let mut buf = [0u8; 4];
        let mut count: i32 = 4;
        let code = r.reg_query_value_ex(
            h,
            Some("Resolution"),
            Some(&mut typ),
            Some(&mut buf[..]),
            Some(&mut count),
        );
        assert_eq!(code, ERROR_SUCCESS);
        assert_eq!(typ, REG_DWORD);
        assert_eq!(count, 4);
        assert_eq!(i32::from_le_bytes(buf), 1000);

        let mut count2: i32 = 4;
        let code = r.reg_query_value_ex(
            h,
            Some("PixelFormats"),
            Some(&mut typ),
            Some(&mut buf[..]),
            Some(&mut count2),
        );
        assert_eq!(code, ERROR_SUCCESS);
        assert_eq!(i32::from_le_bytes(buf), 0xffff);

        // Другое имя под этим ключом — обычный NOT_FOUND.
        let mut count3: i32 = 4;
        let code = r.reg_query_value_ex(
            h,
            Some("Other"),
            None,
            Some(&mut buf[..]),
            Some(&mut count3),
        );
        assert_eq!(code, ERROR_FILE_NOT_FOUND);
    }

    #[test]
    fn default_value_name_for_none() {
        let mut r = mem();
        let h = open_hkcu(&mut r, "SOFTWARE\\DefTest");
        assert_eq!(r.reg_set_value_ex(h, None, REG_DWORD, &42i32.to_le_bytes()), 0);
        // Запись: "<handle>\\<default>".
        assert!(r
            .find_value_index("HKCU\\SOFTWARE\\DefTest\\<default>")
            .is_some());

        let mut buf = [0u8; 4];
        let mut count: i32 = 4;
        let code = r.reg_query_value_ex(h, None, None, Some(&mut buf[..]), Some(&mut count));
        assert_eq!(code, ERROR_SUCCESS);
        assert_eq!(i32::from_le_bytes(buf), 42);
    }

    #[test]
    fn close_key_roots_noop_and_removal() {
        let mut r = mem();
        assert_eq!(r.reg_close_key(HKEY_LOCAL_MACHINE), 0);
        assert_eq!(r.reg_close_key(HKEY_CURRENT_USER), 0);
        // Корневые хэндлы живы.
        assert_eq!(r.handle_name(HKEY_LOCAL_MACHINE), Some("HKLM"));
        assert_eq!(r.handle_name(HKEY_CURRENT_USER), Some("HKCU"));
        // Неизвестный хэндл — тоже 0.
        assert_eq!(r.reg_close_key(987654), 0);

        let h = open_hkcu(&mut r, "SOFTWARE\\CloseMe");
        assert_eq!(r.reg_close_key(h), 0);
        assert_eq!(r.handle_name(h), None);
        // После закрытия запрос через хэндл невалиден.
        let mut buf = [0u8; 4];
        let mut count: i32 = 4;
        assert_eq!(
            r.reg_query_value_ex(h, Some("X"), None, Some(&mut buf[..]), Some(&mut count)),
            1
        );
    }

    #[test]
    fn enum_value_on_created_key_and_bounds() {
        let mut r = mem();
        let (code, h, _) = r.reg_create_key_ex(HKEY_CURRENT_USER, Some("SOFTWARE\\EnumTest"));
        assert_eq!(code, 0);
        let h = h.expect("handle");

        // Запись самого ключа — DIR со значением 45708; index<10 обслуживается.
        let mut typ: i32 = -1;
        let mut buf = [0u8; 16];
        let mut count: i32 = buf.len() as i32;
        let code =
            r.reg_enum_value_a(h, 0, Some(&mut typ), Some(&mut buf[..]), Some(&mut count));
        assert_eq!(code, 0);
        assert_eq!(typ, DIR);
        assert_eq!(&buf[..4], &DIR_VALUE_MAGIC.to_le_bytes());
        // Квирк C: буфер не мал → *count не перезаписывается требуемой длиной.
        assert_eq!(count, 16);

        // index >= 10 — NO_MORE_ITEMS даже для валидного хэндла.
        let mut count2: i32 = 16;
        let code =
            r.reg_enum_value_a(h, 10, None, Some(&mut buf[..]), Some(&mut count2));
        assert_eq!(code, ERROR_NO_MORE_ITEMS);
        // index 9 ещё обслуживается.
        let code =
            r.reg_enum_value_a(h, 9, None, Some(&mut buf[..]), Some(&mut count2));
        assert_eq!(code, 0);

        // Неизвестный хэндл — NO_MORE_ITEMS.
        assert_eq!(
            r.reg_enum_value_a(0x777, 0, None, Some(&mut buf[..]), Some(&mut count2)),
            ERROR_NO_MORE_ITEMS
        );

        // Хэндл открытого-несуществующего ключа (нет записи с таким именем).
        let h2 = open_hkcu(&mut r, "SOFTWARE\\NoEntry");
        assert_eq!(
            r.reg_enum_value_a(h2, 0, None, Some(&mut buf[..]), Some(&mut count2)),
            ERROR_NO_MORE_ITEMS
        );

        // Малый буфер: *count становится требуемой длиной (квирк-ветка).
        let mut small = [0u8; 2];
        let mut count3: i32 = 2;
        let code =
            r.reg_enum_value_a(h, 0, None, Some(&mut small[..]), Some(&mut count3));
        assert_eq!(code, 0);
        assert_eq!(count3, 4);
        assert_eq!(&small[..2], &DIR_VALUE_MAGIC.to_le_bytes()[..2]);
    }

    #[test]
    fn enum_key_ex_always_no_more_items() {
        let mut r = mem();
        assert_eq!(r.reg_enum_key_ex(), ERROR_NO_MORE_ITEMS);
        assert_eq!(r.reg_enum_key_ex(), 259);
    }

    #[test]
    fn encode_decode_roundtrip_with_binary_and_empty_values() {
        let entries = vec![
            RegEntry::new(DIR, "HKLM", Vec::new()),
            RegEntry::new(DIR, "HKCU", Vec::new()),
            RegEntry::new(1, "HKCU\\Bin", vec![0, 1, 0, 255, 0, 65]),
            RegEntry::new(REG_DWORD, "HKCU\\Bin\\Num", 42i32.to_le_bytes().to_vec()),
        ];
        let encoded = encode_registry(&entries);
        // Заголовок: i32 count = 4.
        assert_eq!(i32::from_le_bytes([encoded[0], encoded[1], encoded[2], encoded[3]]), 4);
        let decoded = decode_registry(&encoded);
        assert_eq!(decoded, entries);
    }

    #[test]
    fn decode_tolerates_truncated_tail() {
        let entries = vec![
            RegEntry::new(DIR, "HKLM", Vec::new()),
            RegEntry::new(1, "HKCU\\A", vec![9, 9, 9]),
        ];
        let mut encoded = encode_registry(&entries);
        // Отрезать хвост второй записи (значение обрезано).
        encoded.truncate(encoded.len() - 1);
        let decoded = decode_registry(&encoded);
        // Первая (полная) запись сохранена, неполная отброшена.
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].name, "HKLM");
        // Пустой/короткий вход → пустой список.
        assert!(decode_registry(&[]).is_empty());
        assert!(decode_registry(&[1, 2]).is_empty());
    }

    #[test]
    fn persistence_reload_from_storage_bytes() {
        let bytes = {
            let mut r = mem();
            let h = open_hkcu(&mut r, "SOFTWARE\\Persist");
            assert_eq!(r.reg_set_value_ex(h, Some("V"), 1, b"data\0"), 0);
            r.storage().as_bytes().expect("saved").to_vec()
        };
        // Новый реестр поверх тех же байтов (как повторный open_registry).
        let mut r2 = Registry::init(MemoryRegistryStorage::from_bytes(Some(bytes)));
        let h = open_hkcu(&mut r2, "SOFTWARE\\Persist");
        let mut buf = [0u8; 8];
        let mut count: i32 = 8;
        let code = r2.reg_query_value_ex(h, Some("V"), None, Some(&mut buf[..]), Some(&mut count));
        assert_eq!(code, ERROR_SUCCESS);
        assert_eq!(&buf[..5], b"data\0");
    }

    #[test]
    fn free_registry_clears_and_lazy_reinits_from_storage() {
        let mut r = mem();
        let h = open_hkcu(&mut r, "SOFTWARE\\FreeTest");
        assert_eq!(r.reg_set_value_ex(h, Some("V"), REG_DWORD, &5i32.to_le_bytes()), 0);

        r.free_registry();
        assert!(!r.is_initialized());
        assert_eq!(r.entry_count(), 0);
        assert_eq!(r.handle_name(HKEY_CURRENT_USER), None);

        // Следующий вызов лениво перечитывает хранилище (C: init_registry).
        let mut buf = [0u8; 4];
        let mut count: i32 = 4;
        let code = r.reg_query_value_ex(
            HKEY_CURRENT_USER,
            Some("SOFTWARE\\FreeTest\\V"),
            None,
            Some(&mut buf[..]),
            Some(&mut count),
        );
        assert!(r.is_initialized());
        assert_eq!(code, ERROR_SUCCESS);
        assert_eq!(i32::from_le_bytes(buf), 5);
    }

    #[test]
    fn handle_generation_starts_at_250_and_never_roots() {
        let mut r = mem();
        let (_, h1) = r.reg_open_key_ex(HKEY_CURRENT_USER, Some("A"));
        let (_, h2) = r.reg_open_key_ex(HKEY_CURRENT_USER, Some("B"));
        let (_, h3) = r.reg_open_key_ex(HKEY_LOCAL_MACHINE, Some("C"));
        assert_eq!(h1, Some(250));
        assert_eq!(h2, Some(251));
        assert_eq!(h3, Some(252));
        for h in [h1, h2, h3].iter().flatten() {
            assert_ne!(*h, HKEY_LOCAL_MACHINE);
            assert_ne!(*h, HKEY_CURRENT_USER);
        }
    }

    #[test]
    fn constants_match_original_headers() {
        assert_eq!(HKEY_CURRENT_USER, 0x8000_0001);
        assert_eq!(HKEY_LOCAL_MACHINE, 0x8000_0002);
        assert_eq!(DIR, -25);
        assert_eq!(REG_DWORD, 4);
        assert_eq!(REG_CREATED_NEW_KEY, 1);
        assert_eq!(REG_OPENED_EXISTING_KEY, 2);
        assert_eq!(ERROR_SUCCESS, 0);
        assert_eq!(ERROR_FILE_NOT_FOUND, 2);
        assert_eq!(ERROR_MORE_DATA, 234);
        assert_eq!(ERROR_NO_MORE_ITEMS, 259);
        assert_eq!(ENUM_VALUE_MAX_INDEX, 10);
        assert_eq!(DEFAULT_VALUE_NAME, "<default>");
    }

    #[test]
    fn extern_c_global_roundtrip() {
        // Единственный тест, трогающий глобальное состояние.
        let sub = CString::new("SOFTWARE\\GlobalTest").unwrap();
        let mut newkey: c_int = -1;
        let code = unsafe {
            RegOpenKeyExA(
                HKEY_CURRENT_USER,
                sub.as_ptr(),
                0,
                0,
                &mut newkey,
            )
        };
        assert_eq!(code, 0);
        assert!(newkey >= 250);

        let vname = CString::new("Num").unwrap();
        let payload: i32 = 12345;
        let code = unsafe {
            RegSetValueExA(
                newkey as Long,
                vname.as_ptr(),
                0,
                REG_DWORD as Long,
                &payload as *const i32 as *const c_void,
                4,
            )
        };
        assert_eq!(code, 0);

        let mut typ: c_int = -1;
        let mut data: c_int = 0;
        let mut count: c_int = 4;
        let code = unsafe {
            RegQueryValueExA(
                newkey as Long,
                vname.as_ptr(),
                std::ptr::null_mut(),
                &mut typ,
                &mut data,
                &mut count,
            )
        };
        assert_eq!(code, ERROR_SUCCESS);
        assert_eq!(typ, REG_DWORD);
        assert_eq!(count, 4);
        assert_eq!(data, 12345);

        // EnumValueA по под-хэндлу: записи самого ключа нет → NO_MORE_ITEMS.
        let mut ecount: u32 = 4;
        let mut ebuf = [0u8; 4];
        let code = unsafe {
            RegEnumValueA(
                newkey as HKey,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                ebuf.as_mut_ptr(),
                &mut ecount,
            )
        };
        assert_eq!(code, ERROR_NO_MORE_ITEMS);

        // EnumKeyExA — всегда NO_MORE_ITEMS.
        let code = RegEnumKeyExA(
            newkey as HKey,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        assert_eq!(code, ERROR_NO_MORE_ITEMS);

        assert_eq!(RegCloseKey(newkey as Long), 0);

        // free_registry: глобалка сброшена, значение потеряно (in-memory бэкенд),
        // следующий запрос видит только корни.
        free_registry();
        let mut data2: c_int = 0;
        let mut count2: c_int = 4;
        let code = unsafe {
            RegQueryValueExA(
                HKEY_CURRENT_USER,
                vname.as_ptr(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut data2,
                &mut count2,
            )
        };
        assert_eq!(code, ERROR_FILE_NOT_FOUND);
    }

    fn unique_temp_dir(label: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "w3-b095-{}-{}-{}",
            label,
            std::process::id(),
            nanos
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn stub_storage_neutral_defaults_no_panic() {
        // Нейтральные дефолты трейта: read → None, write → no-op, без паник.
        let mut s = StubRegistryStorage;
        assert_eq!(s.read_all(), None);
        s.write_all(b"discarded");

        // Реестр поверх заглушки: старт с корней, мутации/query работают
        // in-memory, но после free+reinit значение потеряно (read снова None).
        let mut r = Registry::init(StubRegistryStorage);
        assert!(r.is_initialized());
        assert_eq!(r.entry_count(), 2);
        let (code, h) = r.reg_open_key_ex(HKEY_CURRENT_USER, Some("SOFTWARE\\StubTest"));
        assert_eq!(code, 0);
        let h = h.expect("handle");
        assert_eq!(
            r.reg_set_value_ex(h, Some("V"), REG_DWORD, &7i32.to_le_bytes()),
            0
        );
        let mut buf = [0u8; 4];
        let mut count: i32 = 4;
        assert_eq!(
            r.reg_query_value_ex(h, Some("V"), None, Some(&mut buf[..]), Some(&mut count)),
            ERROR_SUCCESS
        );
        assert_eq!(i32::from_le_bytes(buf), 7);

        r.free_registry();
        let mut count2: i32 = 4;
        assert_eq!(
            r.reg_query_value_ex(
                HKEY_CURRENT_USER,
                Some("SOFTWARE\\StubTest\\V"),
                None,
                Some(&mut buf[..]),
                Some(&mut count2)
            ),
            // Ленивый reinit: read_all → None → только корни.
            ERROR_FILE_NOT_FOUND
        );
        assert_eq!(r.entry_count(), 2);
    }

    #[test]
    fn file_storage_roundtrip_reload_and_truncate() {
        let dir = unique_temp_dir("roundtrip");
        let path = dir.join("registry");
        assert!(!path.exists());

        // Прямой roundtrip хранилища через существующий кодек.
        {
            let mut s = FileRegistryStorage::new(&path);
            assert_eq!(s.path(), path.as_path());
            assert_eq!(s.read_all(), None); // нет файла → None (C: fd == -1)
            let entries = vec![
                RegEntry::new(DIR, "HKLM", Vec::new()),
                RegEntry::new(1, "HKCU\\Bin", vec![0, 1, 0, 255]),
            ];
            let encoded = encode_registry(&entries);
            s.write_all(&encoded);
            assert_eq!(std::fs::read(&path).unwrap(), encoded);
            assert_eq!(s.read_all().as_deref(), Some(encoded.as_slice()));
            assert_eq!(decode_registry(&s.read_all().unwrap()), entries);

            // Перезапись коротким содержимым усекает файл целиком.
            let short = encode_registry(&root_entries());
            s.write_all(&short);
            assert_eq!(std::fs::read(&path).unwrap(), short);
        }

        // Registry поверх файла: существующие корни перечитаны с диска.
        let mut r = Registry::new_file(&path);
        assert_eq!(r.entry_count(), 2);
        let (code, h) = r.reg_open_key_ex(HKEY_CURRENT_USER, Some("SOFTWARE\\FileTest"));
        assert_eq!(code, 0);
        let h = h.expect("handle");
        assert_eq!(r.reg_set_value_ex(h, Some("V"), 1, b"hello\0"), 0);
        // Файл на диске — ровно encode_registry текущего состояния.
        assert_eq!(std::fs::read(&path).unwrap(), encode_registry(r.entries()));
        drop(r);

        // Новый экземпляр по тому же пути видит сохранённое значение.
        let mut r2 = Registry::init(FileRegistryStorage::with_path(&path));
        let (code, h2) = r2.reg_open_key_ex(HKEY_CURRENT_USER, Some("SOFTWARE\\FileTest"));
        assert_eq!(code, 0);
        let h2 = h2.expect("handle");
        let mut buf = [0u8; 8];
        let mut count: i32 = 8;
        assert_eq!(
            r2.reg_query_value_ex(h2, Some("V"), None, Some(&mut buf[..]), Some(&mut count)),
            ERROR_SUCCESS
        );
        assert_eq!(&buf[..6], b"hello\0");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_storage_creates_missing_file_and_parents_and_write_failure_no_panic() {
        let dir = unique_temp_dir("create");
        let path = dir.join("nested").join("deep").join("registry");
        assert!(!path.exists());

        // Отсутствующий файл (+ отсутствующие родители): init →
        // create_registry (корни) → write_all создаёт каталоги и файл.
        let r = Registry::new_file(&path);
        assert_eq!(r.entry_count(), 2);
        assert!(path.is_file());
        assert_eq!(
            decode_registry(&std::fs::read(&path).unwrap()),
            root_entries()
        );
        drop(r);

        // Дефолт — буквальный C-путь (IO по нему в тестах не делается).
        assert_eq!(
            FileRegistryStorage::default_path(),
            std::path::PathBuf::from(DEFAULT_REG_PATH)
        );
        assert_eq!(
            FileRegistryStorage::default().path(),
            std::path::Path::new(DEFAULT_REG_PATH)
        );
        assert_eq!(DEFAULT_REG_PATH, "/mnt/data/xash/registry/");

        // Незаписываемый путь (родитель — обычный файл): ни read, ни
        // write не паникуют — ошибка проглатывается, как printf в C.
        let blocker = dir.join("blocker");
        std::fs::write(&blocker, b"x").unwrap();
        let mut s = FileRegistryStorage::new(blocker.join("registry"));
        assert_eq!(s.read_all(), None);
        s.write_all(b"data");
        assert_eq!(s.read_all(), None);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
