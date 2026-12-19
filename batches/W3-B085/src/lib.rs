//! Порт `xash3d/loader/elfdll.c` (292 строки, целиком под `#ifdef HAVE_LIBDL`).
//!
//! Честная находка по исходнику: ELF header/program parsing и mmap в этом файле
//! **нет**. Единственное упоминание дескриптора ELF-библиотеки — закомментированный
//! блок `dlsym(dlhandle, "<name>_elfdll_image")` (строки 257-268), а обходы PE
//! data-directory в `ELFDLL_CreateModref` тоже закомментированы. Реальная логика:
//! обёртка над `dlopen` с ручным проходом по `codec_path`, `get_sobasename`,
//! создание/линковка `WINE_MODREF` и пустой `ELFDLL_UnloadLibrary`. Всё это
//! портировано на байтовых срезах; OS-вызовы (`dlopen`/`dlsym`/`dlclose`/
//! `dlerror`) — за трейтом [`DynLoader`] (реальный FFI на Unix —
//! [`LinuxDynLoader`], нейтральные дефолты вне Unix), `HeapAlloc`/
//! `GetProcessHeap` заменены владением, `SetLastError` — out-параметром.

/// dedup: `wine/windef.h` `HMODULE` (в C сюда кастится указатель `dlhandle`).
pub type HModule = usize;

/// dedup: `wine/module.h` `MODULE32_TYPE` (значения 1/2/3 как в enum C).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Module32Type {
    Pe = 1,
    Elf = 2,
    ElfDll = 3,
}

/// dedup: `dlfcn.h` (glibc). В файле используется только `RTLD_LAZY`.
pub const RTLD_LAZY: i32 = 1;
pub const RTLD_NOW: i32 = 2;

/// dedup: `wine/winerror.h`. `ERROR_BAD_FORMAT` нужен только закомментированному
/// блоку про `elfdll_image`, поэтому здесь не заведён.
pub const ERROR_FILE_NOT_FOUND: u32 = 2;
pub const ERROR_OUTOFMEMORY: u32 = 14;

/// Размер локального буфера в `ELFDLL_dlopen` (`char buffer[256]`).
pub const DLOPEN_BUFFER_SIZE: usize = 256;

/// Размер буферов `name[129]`/`soname[129]` в `ELFDLL_LoadLibraryExA`.
/// В C `strcpy`/`strcat` размер не проверяют (переполнение — UB при basename
/// длиннее 128); в Rust ограничение не навязывается, константа — только память
/// о размере исходных буферов.
pub const SOBASENAME_BUFFER_SIZE: usize = 129;

// ---------------------------------------------------------------------------
// OS-вызовы за трейтом: реальный FFI к libdl на Unix, нейтральные дефолты
// ---------------------------------------------------------------------------

/// Реальные `dl*` из libc (glibc >= 2.34 держит их в самом libc;
/// `#[link(name = "dl")]` на Linux всё равно резолвится). Паттерн —
/// `native_dl` из W3-B081, здесь самодостаточный extern-блок (zero deps).
#[cfg(unix)]
mod native_dl {
    use std::ffi::{c_char, c_void, CStr, CString};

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

    /// `dlopen(name, flags)`; хэндл как `usize`, NULL (неудача) -> `None`.
    /// Внутренний NUL в имени -> `None` без вызова; пустое имя уходит в
    /// `dlopen("")` как есть (glibc: хэндл главной программы).
    pub fn dlopen(name: &[u8], flags: i32) -> Option<usize> {
        let cname = CString::new(name).ok()?;
        let handle = unsafe { ffi::dlopen(cname.as_ptr(), flags) };
        if handle.is_null() {
            None
        } else {
            Some(handle as usize)
        }
    }

    /// `dlsym(handle, symbol)`; адрес как `usize`, NULL -> `None`.
    /// Pending-ошибку сбрасываем заранее, чтобы [`dlerror`] отличал
    /// «символ не найден» от стейла предыдущего лукапа.
    pub fn dlsym(handle: usize, symbol: &[u8]) -> Option<usize> {
        if handle == 0 {
            return None;
        }
        let csym = CString::new(symbol).ok()?;
        let addr = unsafe {
            let _ = ffi::dlerror();
            ffi::dlsym(handle as *mut c_void, csym.as_ptr())
        };
        if addr.is_null() {
            None
        } else {
            Some(addr as usize)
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

    /// Текст последней ошибки загрузчика (`dlerror()`); копия до следующего
    /// `dl*`-вызова. Нет ошибки (NULL) -> пустая строка.
    pub fn dlerror() -> String {
        let ptr = unsafe { ffi::dlerror() };
        if ptr.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(ptr as *const c_char) }
                .to_string_lossy()
                .into_owned()
        }
    }
}

/// Локальный трейт для `dlopen`/`dlsym`/`dlclose`/`dlerror` из `dlfcn.h`.
/// Handle моделируется как `usize` (в C `void*`, в `LoadLibraryExA` кастится
/// в `(int)dlhandle` — 64-битное усечение в Rust не повторяется).
///
/// Дефолты: на Unix — настоящие `dl*` (см. `native_dl`, тот же FFI, что у
/// [`LinuxDynLoader`]); на не-Unix — нейтральные (NULL/`None`, пустая
/// ошибка, no-op). `dlsym` (дефолтный, необязательный для существующих
/// impl'ов) добавлен под закомментированный в C `dlsym("<name>_elfdll_image")`.
pub trait DynLoader {
    fn dlopen(&mut self, name: &[u8], flags: i32) -> Option<usize> {
        #[cfg(unix)]
        {
            native_dl::dlopen(name, flags)
        }
        #[cfg(not(unix))]
        {
            let _ = (name, flags);
            None
        }
    }
    fn dlsym(&self, handle: usize, symbol: &[u8]) -> Option<usize> {
        #[cfg(unix)]
        {
            native_dl::dlsym(handle, symbol)
        }
        #[cfg(not(unix))]
        {
            let _ = (handle, symbol);
            None
        }
    }
    fn dlclose(&mut self, handle: usize) {
        #[cfg(unix)]
        {
            native_dl::dlclose(handle);
        }
        #[cfg(not(unix))]
        {
            let _ = handle;
        }
    }
    fn dlerror(&self) -> String {
        #[cfg(unix)]
        {
            native_dl::dlerror()
        }
        #[cfg(not(unix))]
        {
            String::new()
        }
    }
}

/// Конкретный Linux/unix-лоадер: на Unix — настоящие
/// `dlopen`/`dlsym`/`dlclose`/`dlerror` из libdl (`native_dl` выше);
/// на не-Unix — дефолты трейта (NULL/`None`, пустая ошибка, no-op).
#[derive(Debug, Default, Clone, Copy)]
pub struct LinuxDynLoader;

#[cfg(unix)]
impl DynLoader for LinuxDynLoader {
    fn dlopen(&mut self, name: &[u8], flags: i32) -> Option<usize> {
        native_dl::dlopen(name, flags)
    }
    fn dlsym(&self, handle: usize, symbol: &[u8]) -> Option<usize> {
        native_dl::dlsym(handle, symbol)
    }
    fn dlclose(&mut self, handle: usize) {
        native_dl::dlclose(handle);
    }
    fn dlerror(&self) -> String {
        native_dl::dlerror()
    }
}

#[cfg(not(unix))]
impl DynLoader for LinuxDynLoader {}

/// Прежнее имя стаб-лоадера (совместимость API): теперь то же, что
/// [`LinuxDynLoader`] — реальный FFI на Unix, нейтральный вне Unix.
pub type TodoDynLoader = LinuxDynLoader;

// ---------------------------------------------------------------------------
// Минимальные типы (все — dedup, помечены у каждого)
// ---------------------------------------------------------------------------

/// dedup: `struct elfdll_image` из этого же файла (строки 38-42).
/// В C используется только закомментированным блоком (`dlsym` на
/// `"<name>_elfdll_image"`), активной логики с ним нет.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElfdllImage {
    pub pe_module_start: HModule,
    pub pe_module_size: u32,
}

/// dedup: `WINE_MODREF` из `wine/module.h`, только поля, которые этот файл
/// записывает (+ обнулённые `HEAP_ZERO_MEMORY` счётчики). В C `modname` —
/// указатель внутрь `filename` (после последнего `'\\'`); здесь — владеющая
/// копия того же суффикса. Поисковые `next`/`prev` из C заменены индексами
/// в [`ModrefRegistry`] (см. [`ModrefNode`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WineModref {
    pub module: HModule,
    pub module_type: Module32Type,
    pub filename: Vec<u8>,
    pub modname: Vec<u8>,
    pub n_deps: i32,
    pub flags: i32,
    pub ref_count: i32,
}

impl WineModref {
    /// Чистая часть `ELFDLL_CreateModref` без линковки и без `HeapAlloc`:
    /// `type = MODULE32_ELF`, `filename = path`, `modname` — после последнего
    /// `'\\'` (или весь путь, если `'\\'` нет; `'/'` не учитывается — как в C).
    pub fn new(module: HModule, path: &[u8]) -> Self {
        WineModref {
            module,
            module_type: Module32Type::Elf,
            filename: path.to_vec(),
            modname: modname_of(path).to_vec(),
            n_deps: 0,
            flags: 0,
            ref_count: 0,
        }
    }

    pub fn new_str(module: HModule, path: &str) -> Self {
        Self::new(module, path.as_bytes())
    }
}

/// dedup: `struct modref_list` из `wine/module.h`. `prev`/`next` — индексы
/// узлов реестра вместо указателей; хвост (`local_wm`) хранит реестр.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModrefNode {
    pub wm: WineModref,
    pub prev: Option<usize>,
    pub next: Option<usize>,
}

/// dedup: глобальный `local_wm` (`loader/loader.h`, определение в `module.c`) —
/// указатель на хвостовой узел списка modref'ов.
#[derive(Debug, Default)]
pub struct ModrefRegistry {
    pub nodes: Vec<ModrefNode>,
    pub tail: Option<usize>,
}

impl ModrefRegistry {
    pub fn new() -> Self {
        ModrefRegistry {
            nodes: Vec::new(),
            tail: None,
        }
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Линковка из `ELFDLL_CreateModref` (строки 212-225), дословно:
    /// если хвост есть — новый узел становится его `next`, его `prev` — старый
    /// хвост, хвост сдвигается на новый узел; иначе `prev = next = None`.
    /// Возвращает индекс созданного узла (в C — указатель `WINE_MODREF*`).
    pub fn link(&mut self, wm: WineModref) -> usize {
        let idx = self.nodes.len();
        let prev = self.tail;
        if let Some(t) = prev {
            self.nodes[t].next = Some(idx);
        }
        self.nodes.push(ModrefNode {
            wm,
            prev,
            next: None,
        });
        self.tail = Some(idx);
        idx
    }
}

// ---------------------------------------------------------------------------
// Чистая логика (байтовые срезы, как `char*` в C)
// ---------------------------------------------------------------------------

/// Макрос `RVA(base, va)` из файла: `((DWORD)base) + ((DWORD)va)` — с
/// 32-битным усечением и wraparound, как `DWORD`-арифметика в C.
/// В активном коде не используется (только закомментированные обходы).
pub const fn rva(base: HModule, va: u32) -> u32 {
    (base as u32).wrapping_add(va)
}

/// `modname` по C: `strrchr(filename, '\\')`, нет — весь `filename`, есть — после него.
/// Только `'\\'`, прямой слэш не режет (квирк сохранён и покрыт тестом).
pub fn modname_of(filename: &[u8]) -> &[u8] {
    match filename.iter().rposition(|&b| b == b'\\') {
        Some(i) => &filename[i + 1..],
        None => filename,
    }
}

/// Отрезание расширения + `tolower` из `get_sobasename` хвостовой части.
fn strip_extension_lowercase(s: &[u8]) -> Vec<u8> {
    let end = s.iter().rposition(|&b| b == b'.').unwrap_or(s.len());
    s[..end].iter().map(|&b| b.to_ascii_lowercase()).collect()
}

/// Порт `get_sobasename` (строки 115-147) на байтах:
/// basename режется по последнему `'/'`, но если после него (строго после
/// последнего `'/'`) есть `'\\'`, basename начинается после него; если `'/'`
/// нет вообще — по последнему `'\\'`. Затем отрезается расширение по
/// последнему `'.'` (включая случай ведущей точки → пустая строка) и всё
/// приводится к нижнему регистру (`tolower` в C для байтов — ASCII).
pub fn get_sobasename_bytes(path: &[u8]) -> Vec<u8> {
    let start = match path.iter().rposition(|&b| b == b'/') {
        Some(slash) => match path[slash + 1..].iter().rposition(|&b| b == b'\\') {
            // C: cp = strrchr(cptr+1, '\\'); if (cp && cp > cptr) cptr = cp;
            Some(rel) => slash + 1 + rel,
            None => slash,
        },
        None => match path.iter().rposition(|&b| b == b'\\') {
            Some(i) => i,
            None => return strip_extension_lowercase(path),
        },
    };
    strip_extension_lowercase(&path[start + 1..])
}

/// Строковая обёртка: не-UTF8 байты теряются в `U+FFFD` (в C такого нет,
/// там голый `char*`); для чистых ASCII-путей эквивалентна C.
pub fn get_sobasename(path: &str) -> String {
    String::from_utf8_lossy(&get_sobasename_bytes(path.as_bytes())).into_owned()
}

/// Порт `ELFDLL_dlopen` (строки 52-108): сначала `dlopen(libname)` как есть,
/// затем проход по `codec_path`, разрезанной по `':'` (цикл — пока остаток
/// не пуст, как `while(ldpath && *ldpath)`; пустой сегмент даёт кандидата
/// равного самому `libname`). Кандидат: `seg + '/' + libname` при непустом
/// `seg`, иначе просто `libname`. Если `seg.len() + namelen + 1 >= 256` —
/// `ERR("Buffer overflow!")` и выход (кандидат не пробуется, дальнейшие
/// сегменты не рассматриваются). `TRACE`-лог в Rust не ведётся.
pub fn elfdll_dlopen(
    loader: &mut dyn DynLoader,
    libname: &[u8],
    flags: i32,
    codec_path: &[u8],
) -> Option<usize> {
    if let Some(handle) = loader.dlopen(libname, flags) {
        return Some(handle);
    }
    let mut rest = codec_path;
    while !rest.is_empty() {
        let (seg, next) = match rest.iter().position(|&b| b == b':') {
            Some(i) => (&rest[..i], Some(&rest[i + 1..])),
            None => (rest, None),
        };
        if seg.len() + libname.len() + 1 >= DLOPEN_BUFFER_SIZE {
            return None;
        }
        let mut candidate = Vec::with_capacity(seg.len() + 1 + libname.len());
        if !seg.is_empty() {
            candidate.extend_from_slice(seg);
            candidate.push(b'/');
        }
        candidate.extend_from_slice(libname);
        if let Some(handle) = loader.dlopen(&candidate, flags) {
            return Some(handle);
        }
        match next {
            Some(n) => rest = n,
            None => break,
        }
    }
    None
}

/// Порт `ELFDLL_CreateModref` (строки 166-229): создание [`WineModref`] и
/// линковка в реестр в хвост. Ветка отказа `HeapAlloc` (`return NULL`)
/// в Rust недостижима (владеющая аллокация), поэтому возврат — всегда индекс.
pub fn create_modref(registry: &mut ModrefRegistry, hmodule: HModule, path: &[u8]) -> usize {
    registry.link(WineModref::new(hmodule, path))
}

/// Порт `ELFDLL_LoadLibraryExA` (строки 236-280):
/// `soname = get_sobasename(path) + ".so"`, загрузка через [`elfdll_dlopen`]
/// с `RTLD_LAZY`; при неудаче — `SetLastError(ERROR_FILE_NOT_FOUND)` (в Rust
/// out-параметр `last_error`; `WARN` с текстом `dlerror()` вызывается ради
/// паритета, но никуда не пишется) и `None`. При успехе — `create_modref`
/// с хэндлом как `HMODULE`. Параметр `flags` в C не используется.
/// Ветка отказа `CreateModref` с `dlclose` + `ERROR_OUTOFMEMORY` в Rust
/// недостижима (см. [`create_modref`]). Закомментированный `dlsym`-блок про
/// `elfdll_image` не портирован как логика — только тип [`ElfdllImage`].
pub fn elfdll_load_library_ex_a(
    loader: &mut dyn DynLoader,
    registry: &mut ModrefRegistry,
    codec_path: &[u8],
    path: &[u8],
    _flags: u32,
    last_error: &mut u32,
) -> Option<usize> {
    let mut soname = get_sobasename_bytes(path);
    soname.extend_from_slice(b".so");

    let handle = match elfdll_dlopen(loader, &soname, RTLD_LAZY, codec_path) {
        Some(h) => h,
        None => {
            let _ = loader.dlerror(); // WARN("Could not load %s (%s)", soname, dlerror())
            *last_error = ERROR_FILE_NOT_FOUND;
            return None;
        }
    };

    Some(create_modref(registry, handle, path))
}

/// Порт `ELFDLL_UnloadLibrary` (строки 288-290): пустое тело в C — аргумент
/// игнорируется, ничего не выгружается и не освобождается. Сохранено как есть.
pub fn elfdll_unload_library(_wm: Option<&WineModref>) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct FakeLoader {
        handles: HashMap<Vec<u8>, usize>,
        attempts: Vec<Vec<u8>>,
        error: String,
    }

    impl FakeLoader {
        fn new(pairs: &[(&[u8], usize)]) -> Self {
            FakeLoader {
                handles: pairs.iter().map(|(k, v)| (k.to_vec(), *v)).collect(),
                attempts: Vec::new(),
                error: "fake dlerror".to_string(),
            }
        }
    }

    impl DynLoader for FakeLoader {
        fn dlopen(&mut self, name: &[u8], _flags: i32) -> Option<usize> {
            self.attempts.push(name.to_vec());
            self.handles.get(name).copied()
        }
        fn dlclose(&mut self, _handle: usize) {}
        fn dlerror(&self) -> String {
            self.error.clone()
        }
    }

    // -- get_sobasename -----------------------------------------------------

    #[test]
    fn sobasename_unix_path_and_lowercase() {
        assert_eq!(get_sobasename_bytes(b"/a/b/LIBFOO.SO"), b"libfoo");
        assert_eq!(get_sobasename("/a/b/libfoo.so"), "libfoo");
    }

    #[test]
    fn sobasename_backslash_only_and_mixed() {
        assert_eq!(get_sobasename_bytes(b"C:\\dir\\Foo.DLL"), b"foo");
        assert_eq!(get_sobasename_bytes(b"a/b\\c.dLL"), b"c");
        // '\\' до последнего '/' игнорируется: поиск '\\' идёт только после '/'.
        assert_eq!(get_sobasename_bytes(b"a\\b/c.dll"), b"c");
    }

    #[test]
    fn sobasename_no_separator_and_extension_rules() {
        assert_eq!(get_sobasename_bytes(b"noext"), b"noext");
        assert_eq!(get_sobasename_bytes(b"a.b.c.so"), b"a.b.c");
        assert_eq!(get_sobasename_bytes(b".hidden"), b"");
        assert_eq!(get_sobasename_bytes(b""), b"");
        assert_eq!(get_sobasename_bytes(b"/a/"), b"");
        assert_eq!(get_sobasename_bytes(b"\\"), b"");
    }

    #[test]
    fn sobasename_non_ascii_bytes_preserved_except_ascii_lower() {
        assert_eq!(get_sobasename_bytes(b"\xff/FOO.SO"), b"foo");
        assert_eq!(get_sobasename_bytes(b"/\xc4LIB.SO"), b"\xc4lib");
    }

    // -- modname_of ----------------------------------------------------------

    #[test]
    fn modname_splits_only_on_backslash() {
        assert_eq!(modname_of(b"C:\\a\\b.dll"), b"b.dll");
        // Квирк C: '/' не режет, modname — весь путь.
        assert_eq!(modname_of(b"a/b.dll"), b"a/b.dll");
        assert_eq!(modname_of(b"b.dll"), b"b.dll");
        assert_eq!(modname_of(b""), b"");
        assert_eq!(modname_of(b"a\\"), b"");
    }

    // -- rva ------------------------------------------------------------------

    #[test]
    fn rva_truncates_to_u32_and_wraps() {
        assert_eq!(rva(0x1000, 0x20), 0x1020);
        assert_eq!(rva(0x1_0000_0005, 0x10), 0x15);
        assert_eq!(rva(0xffff_ffff, 2), 1);
    }

    // -- elfdll_dlopen --------------------------------------------------------

    #[test]
    fn dlopen_direct_hit_skips_codec_path() {
        let mut l = FakeLoader::new(&[(b"foo.so", 0xabc)]);
        let h = elfdll_dlopen(&mut l, b"foo.so", RTLD_LAZY, b"/x:/y");
        assert_eq!(h, Some(0xabc));
        assert_eq!(l.attempts, vec![b"foo.so".to_vec()]);
    }

    #[test]
    fn dlopen_fallback_walks_codec_path_in_order() {
        let mut l = FakeLoader::new(&[(b"/usr/lib/foo.so", 7)]);
        let h = elfdll_dlopen(&mut l, b"foo.so", RTLD_LAZY, b"/opt/codecs:/usr/lib");
        assert_eq!(h, Some(7));
        assert_eq!(
            l.attempts,
            vec![
                b"foo.so".to_vec(),
                b"/opt/codecs/foo.so".to_vec(),
                b"/usr/lib/foo.so".to_vec(),
            ]
        );
    }

    #[test]
    fn dlopen_empty_segments_and_trailing_colon() {
        // Пустой сегмент (ведущий ':') -> кандидат == libname (повторная попытка).
        let mut l = FakeLoader::new(&[]);
        assert_eq!(elfdll_dlopen(&mut l, b"foo.so", 1, b":/x"), None);
        assert_eq!(
            l.attempts,
            vec![b"foo.so".to_vec(), b"foo.so".to_vec(), b"/x/foo.so".to_vec()]
        );
        // Хвостовой ':' -> следующий остаток пуст, цикл заканчивается.
        let mut l = FakeLoader::new(&[]);
        assert_eq!(elfdll_dlopen(&mut l, b"foo.so", 1, b"/x:"), None);
        assert_eq!(l.attempts.len(), 2);
        // Пустой codec_path -> только прямая попытка.
        let mut l = FakeLoader::new(&[]);
        assert_eq!(elfdll_dlopen(&mut l, b"foo.so", 1, b""), None);
        assert_eq!(l.attempts, vec![b"foo.so".to_vec()]);
    }

    #[test]
    fn dlopen_buffer_overflow_boundary() {
        // libname len = 6 ("foo.so"); seg len 248: 248+6+1=255 < 256 — пробуется.
        let seg248 = vec![b'a'; 248];
        let mut l = FakeLoader::new(&[]);
        assert_eq!(elfdll_dlopen(&mut l, b"foo.so", 1, &seg248), None);
        assert_eq!(l.attempts.len(), 2);
        assert_eq!(l.attempts[1].len(), 248 + 1 + 6);
        // seg len 249: 249+6+1=256 >= 256 — overflow, кандидат не пробуется.
        let seg249 = vec![b'a'; 249];
        let mut l = FakeLoader::new(&[]);
        assert_eq!(elfdll_dlopen(&mut l, b"foo.so", 1, &seg249), None);
        assert_eq!(l.attempts, vec![b"foo.so".to_vec()]);
    }

    #[test]
    fn dlopen_overflow_after_success_never_reached() {
        // Успех в первом сегменте — overflow второго не рассматривается.
        let big = vec![b'a'; 249];
        let mut codec = b"/ok:".to_vec();
        codec.extend_from_slice(&big);
        let mut l = FakeLoader::new(&[(b"/ok/foo.so", 9)]);
        assert_eq!(elfdll_dlopen(&mut l, b"foo.so", 1, &codec), Some(9));
        assert_eq!(l.attempts.len(), 2);
    }

    #[test]
    fn dlopen_first_segment_overflow_stops_all() {
        // Overflow первого сегмента обрывает проход: /ok не пробуется.
        let big = vec![b'a'; 249];
        let mut codec = big.clone();
        codec.extend_from_slice(b":/ok");
        let mut l = FakeLoader::new(&[(b"/ok/foo.so", 9)]);
        assert_eq!(elfdll_dlopen(&mut l, b"foo.so", 1, &codec), None);
        assert_eq!(l.attempts, vec![b"foo.so".to_vec()]);
    }

    // -- create_modref / registry ---------------------------------------------

    #[test]
    fn create_modref_fields_and_tail_linking() {
        let mut reg = ModrefRegistry::new();
        assert!(reg.is_empty());
        let a = create_modref(&mut reg, 0x1111, b"C:\\codecs\\Foo.DLL");
        let b = create_modref(&mut reg, 0x2222, b"bar.dll");
        assert_eq!((a, b), (0, 1));
        assert_eq!(reg.len(), 2);
        assert_eq!(reg.tail, Some(1));
        assert_eq!(reg.nodes[0].prev, None);
        assert_eq!(reg.nodes[0].next, Some(1));
        assert_eq!(reg.nodes[1].prev, Some(0));
        assert_eq!(reg.nodes[1].next, None);
        let wm = &reg.nodes[0].wm;
        assert_eq!(wm.module, 0x1111);
        assert_eq!(wm.module_type, Module32Type::Elf);
        assert_eq!(wm.module_type as u32, 2);
        assert_eq!(wm.filename, b"C:\\codecs\\Foo.DLL");
        assert_eq!(wm.modname, b"Foo.DLL");
        assert_eq!((wm.n_deps, wm.flags, wm.ref_count), (0, 0, 0));
        // '/' в имени не режет modname.
        assert_eq!(reg.nodes[1].wm.modname, b"bar.dll");
    }

    // -- elfdll_load_library_ex_a ---------------------------------------------

    #[test]
    fn load_library_success_via_codec_path() {
        let mut l = FakeLoader::new(&[(b"/usr/lib/foobar.so", 0x1234)]);
        let mut reg = ModrefRegistry::new();
        let mut last_error = 999u32;
        let idx = elfdll_load_library_ex_a(
            &mut l,
            &mut reg,
            b"/opt/codecs:/usr/lib",
            b"C:\\codecs\\FooBar.DLL",
            0,
            &mut last_error,
        );
        assert_eq!(idx, Some(0));
        assert_eq!(last_error, 999); // не тронут при успехе
        assert_eq!(
            l.attempts,
            vec![
                b"foobar.so".to_vec(),
                b"/opt/codecs/foobar.so".to_vec(),
                b"/usr/lib/foobar.so".to_vec(),
            ]
        );
        let wm = &reg.nodes[0].wm;
        assert_eq!(wm.module, 0x1234);
        assert_eq!(wm.module_type, Module32Type::Elf);
        assert_eq!(wm.filename, b"C:\\codecs\\FooBar.DLL");
        assert_eq!(wm.modname, b"FooBar.DLL");
    }

    #[test]
    fn load_library_failure_sets_file_not_found() {
        let mut l = FakeLoader::new(&[]);
        let mut reg = ModrefRegistry::new();
        let mut last_error = 999u32;
        let idx = elfdll_load_library_ex_a(
            &mut l,
            &mut reg,
            b"/nowhere",
            b"missing.dll",
            0,
            &mut last_error,
        );
        assert_eq!(idx, None);
        assert_eq!(last_error, ERROR_FILE_NOT_FOUND);
        assert!(reg.is_empty());
    }

    // -- unload ----------------------------------------------------------------

    #[test]
    fn unload_is_noop_as_in_c() {
        let mut reg = ModrefRegistry::new();
        let idx = create_modref(&mut reg, 0x55, b"x.dll");
        elfdll_unload_library(Some(&reg.nodes[idx].wm));
        elfdll_unload_library(None);
        assert_eq!(reg.len(), 1);
        assert_eq!(reg.tail, Some(0));
    }

    // -- LinuxDynLoader (реальный FFI) ------------------------------------------

    #[cfg(unix)]
    #[test]
    fn linux_dyn_loader_real_dlopen_dlsym_dlclose_dlerror() {
        let mut l = LinuxDynLoader;
        // Несуществующая библиотека: NULL -> None, dlerror() непуст.
        assert_eq!(
            l.dlopen(b"w3_b085_definitely_missing_lib.so", RTLD_LAZY),
            None
        );
        let err = l.dlerror();
        assert!(!err.is_empty(), "dlerror after failed dlopen must be set");
        // Внутренний NUL в имени: None без паники и без вызова dlopen.
        assert_eq!(l.dlopen(b"lib\x00c.so.6", RTLD_LAZY), None);
        // Пустое имя — как в C: glibc dlopen("") даёт хэндл главной программы.
        let main_handle = l.dlopen(b"", RTLD_LAZY).expect("dlopen(\"\") on glibc");
        assert_ne!(main_handle, 0);
        // libc грузится, strlen резолвится, отсутствующий символ — None.
        let handle = l
            .dlopen(b"libc.so.6", RTLD_LAZY)
            .expect("libc.so.6 must dlopen on Linux");
        assert_ne!(handle, 0);
        let addr = l.dlsym(handle, b"strlen").expect("strlen must resolve");
        assert_ne!(addr, 0);
        assert_eq!(l.dlsym(handle, b"w3_b085_no_such_symbol"), None);
        assert_eq!(l.dlsym(0, b"strlen"), None);
        // dlclose реального хэндла и NULL — без паники.
        l.dlclose(handle);
        l.dlclose(0);
        // Прежнее имя стаба — тот же реальный лоадер (alias).
        let mut legacy: TodoDynLoader = LinuxDynLoader;
        let legacy_handle = legacy.dlopen(b"libc.so.6", RTLD_LAZY);
        assert!(legacy_handle.is_some());
        if let Some(h) = legacy_handle {
            legacy.dlclose(h);
        }
    }

    // -- типы-дубли -------------------------------------------------------------

    #[test]
    fn dedup_type_values() {
        assert_eq!(Module32Type::Pe as u32, 1);
        assert_eq!(Module32Type::ElfDll as u32, 3);
        let img = ElfdllImage {
            pe_module_start: 0x400000,
            pe_module_size: 0x2000,
        };
        assert_eq!(img.pe_module_size, 0x2000);
    }
}
