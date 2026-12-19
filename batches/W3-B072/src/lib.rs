//! W3-B072 — порт `xash3d/engine/platform/android/dlsym-weak.{cpp,h}`.
//!
//! Оригинал целиком под `#ifdef __ANDROID__`: кастомный `dlsym_weak()` для
//! бага bionic libc на Android < 5.0. Он **не** вызывает libc `dlsym`, а
//! сам лезет в таблицы загруженного `.so` (`soinfo` линкера bionic):
//! считает SysV ELF-хэш имени, идёт по `bucket[hash % nbucket]` и цепочке
//! `chain[]`, берёт первое определение с биндом GLOBAL/WEAK и
//! `st_shndx != SHN_UNDEF`, адрес — `st_value + base` (load bias).
//!
//! Что здесь реально:
//! - Табличная логика: [`elfhash`] (SysV, wrapping-u32), обход bucket/chain,
//!   приоритет/фильтры (`GLOBAL|WEAK`, пропуск `SHN_UNDEF` и LOCAL,
//!   первое совпадение в порядке цепочки побеждает — как в C), сборка
//!   адреса `st_value + base`, [`InMemoryResolver`] поверх ручных таблиц.
//! - Нативный Linux/desktop резолв: настоящий `dlopen`/`dlsym`/`dlclose`
//!   через FFI (`extern "C"`, `#[link(name="dl")]` на Linux/Android) —
//!   [`NativeWeakSymbolResolver`], свободные [`dlopen_native`] /
//!   [`dlsym_native`] / [`dlsym_weak`] / [`dlclose_native`]. На Linux
//!   динамический линкер сам корректно разрешает weak-символы, поэтому
//!   ручной обход `soinfo` не нужен: [`AndroidWeakSymbolResolver`]
//!   вне Android делегирует в `dlsym` по открытому хэндлу.
//! - Android-only путь (ручной обход таблиц bionic `soinfo` под баг
//!   libc `dlsym` на Android < 5.0) — `cfg(target_os = "android")`:
//!   layout `soinfo`/`Elf_Sym` там версионно-зависим и в этом крейту
//!   не воспроизводится, поэтому возвращается `None`/NULL (graceful),
//!   а [`WeakSymbolResolver::resolve_or_err`] отдаёт [`LookupFailure`]
//!   с тэгом [`DYLSYM_WEAK_LOG_TAG`] — как лог оригинала у вызывающего.
//!   Сам `__android_log_print` здесь не вызывается.
//!
//! Никакого C++ name-mangling в оригинале нет: имя символа сравнивается
//! байт-в-байт с C-строкой из `strtab`. «Манглинг» здесь — только
//! [`elfhash`] для выбора бакета.

use std::collections::HashMap;

/// Бинд `STB_LOCAL` (в C-цикле такие записи просто пропускаются).
pub const STB_LOCAL: u8 = 0;
/// Бинд `STB_GLOBAL`.
pub const STB_GLOBAL: u8 = 1;
/// Бинд `STB_WEAK`.
pub const STB_WEAK: u8 = 2;
/// Индекс секции `SHN_UNDEF`: символ не определён в этом модуле.
pub const SHN_UNDEF: u16 = 0;

/// Тэг лога оригинала: `__android_log_print(ANDROID_LOG_ERROR, "dlsym-weak", ...)`.
pub const DYLSYM_WEAK_LOG_TAG: &str = "dlsym-weak";

/// `ELF_ST_BIND(st_info)`.
pub const fn elf_st_bind(st_info: u8) -> u8 {
    st_info >> 4
}

/// `ELF_ST_TYPE(st_info)`.
pub const fn elf_st_type(st_info: u8) -> u8 {
    st_info & 0xf
}

/// SysV ELF hash из `elfhash()` оригинала, побайтово:
///
/// ```text
/// h = 0
/// while (*name) { h = (h << 4) + *name++; g = h & 0xf0000000; h ^= g; h ^= g >> 24; }
/// ```
///
/// Арифметика — wrapping `u32` (в C это unsigned overflow по модулю 2^32).
/// Останавливается на первом нулевом байте, как C-строка.
pub fn elfhash_bytes(name: &[u8]) -> u32 {
    let mut h: u32 = 0;
    for &b in name {
        if b == 0 {
            break;
        }
        h = h.wrapping_shl(4).wrapping_add(u32::from(b));
        let g = h & 0xf000_0000;
        h ^= g;
        h ^= g >> 24;
    }
    h
}

/// [`elfhash_bytes`] для байтов C-строки (стоп на первом `\0`) — тот же вызов,
/// что `elfhash(const char*)` в оригинале; имя оставлено для читаемости мест.
pub fn elfhash_cstr(name: &[u8]) -> u32 {
    elfhash_bytes(name)
}

/// [`elfhash_bytes`] для `&str` (байты UTF-8, стоп на `\0`, если встретится).
pub fn elfhash(name: &str) -> u32 {
    elfhash_bytes(name.as_bytes())
}

/// Индекс бакета `hash % nbucket`. В C при `nbucket == 0` это UB/деление на
/// ноль; здесь — `None` (вызывающий трактует как «не найдено»).
pub fn bucket_index(hash: u32, nbucket: usize) -> Option<usize> {
    if nbucket == 0 {
        None
    } else {
        Some(hash as usize % nbucket)
    }
}

/// Минимальная модель `Elf_Sym` линкера bionic (поля, нужные поиску).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ElfSym {
    /// Смещение имени в `strtab`.
    pub st_name: u32,
    /// `st_info`: старший нибл — бинд, младший — тип.
    pub st_info: u8,
    pub st_other: u8,
    /// Индекс секции; `SHN_UNDEF` — не определено.
    pub st_shndx: u16,
    /// Значение символа в модуле (в оригинале — `Elf32_Word`/`Elf64_Addr`
    /// в зависимости от битности; здесь единый адресный `u64`).
    pub st_value: u64,
    pub st_size: u64,
}

impl ElfSym {
    pub const fn new(st_name: u32, bind: u8, typ: u8, st_shndx: u16, st_value: u64) -> Self {
        Self {
            st_name,
            st_info: (bind << 4) | (typ & 0xf),
            st_other: 0,
            st_shndx,
            st_value,
            st_size: 0,
        }
    }

    pub const fn from_info(st_name: u32, st_info: u8, st_shndx: u16, st_value: u64) -> Self {
        Self {
            st_name,
            st_info,
            st_other: 0,
            st_shndx,
            st_value,
            st_size: 0,
        }
    }

    pub const fn bind(&self) -> u8 {
        elf_st_bind(self.st_info)
    }

    pub const fn typ(&self) -> u8 {
        elf_st_type(self.st_info)
    }

    /// Бинд GLOBAL или WEAK — единственные, которые рассматривает оригинал.
    pub const fn is_global_or_weak(&self) -> bool {
        self.bind() == STB_GLOBAL || self.bind() == STB_WEAK
    }

    pub const fn is_undef(&self) -> bool {
        self.st_shndx == SHN_UNDEF
    }

    /// Кандидат в результат `dlsym_weak`: GLOBAL/WEAK и определён не здесь-UNDEF.
    pub const fn is_defined_global_or_weak(&self) -> bool {
        self.is_global_or_weak() && !self.is_undef()
    }
}

/// Минимальная модель `soinfo` bionic: таблицы одного загруженного модуля
/// и его `base` (load bias). Валидный `soinfo` на Android заполняет линкер;
/// здесь таблицы задаются вручную (тесты / in-memory резолвер).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SoInfo {
    pub symtab: Vec<ElfSym>,
    /// Байты таблицы строк; имена символов — C-строки по смещению `st_name`.
    pub strtab: Vec<u8>,
    /// `bucket[hash % nbucket]` — стартовый индекс цепочки (0 = пусто).
    pub bucket: Vec<u32>,
    /// `chain[n]` — следующий индекс в той же цепочке (0 = конец).
    pub chain: Vec<u32>,
    /// База загрузки модуля (в C — `found->base`, он же load_bias).
    pub base: u64,
}

impl SoInfo {
    pub fn new(
        symtab: Vec<ElfSym>,
        strtab: Vec<u8>,
        bucket: Vec<u32>,
        chain: Vec<u32>,
        base: u64,
    ) -> Self {
        Self {
            symtab,
            strtab,
            bucket,
            chain,
            base,
        }
    }

    /// `nbucket` оригинала выводится из длины `bucket`.
    pub fn nbucket(&self) -> usize {
        self.bucket.len()
    }

    /// Имя символа как байты C-строки из `strtab` (без завершающего `\0`);
    /// `None`, если смещение вне таблицы.
    pub fn sym_name<'a>(&'a self, sym: &ElfSym) -> Option<&'a [u8]> {
        let start = sym.st_name as usize;
        let slice = self.strtab.get(start..)?;
        let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
        Some(&slice[..end])
    }

    /// Все кандидаты поиска в порядке цепочки: имя совпало байт-в-байт
    /// (как `strcmp` в оригинале), бинд GLOBAL/WEAK, `st_shndx != SHN_UNDEF`.
    ///
    /// ПРИОРИТЕТ (как в C): первый подходящий элемент цепочки побеждает.
    /// GLOBAL формально **не** приоритетнее WEAK — выигрывает тот, кто
    /// раньше в цепочке; LOCAL и UNDEF просто пропускаются.
    ///
    /// Защита от битых таблиц (в C был бы UB/зацикливание): выход за
    /// пределы `bucket`/`chain`/`symtab` или цикл в цепочке обрывают поиск.
    pub fn lookup_candidates(&self, hash: u32, name: &str) -> Vec<&ElfSym> {
        let name_bytes = name.as_bytes();
        // Верхняя граница шагов: валидная цепочка не длиннее таблиц;
        // +1 запас — и цикл в битых данных гарантированно обрывается.
        let max_steps = self.chain.len().max(self.symtab.len()).saturating_add(1);
        let mut next = bucket_index(hash, self.nbucket())
            .and_then(|idx| self.bucket.get(idx).copied())
            .unwrap_or(0);
        let mut out = Vec::new();
        let mut steps = 0usize;
        while next != 0 && steps <= max_steps {
            steps += 1;
            let cur = next;
            next = self.chain.get(cur as usize).copied().unwrap_or(0);
            let Some(sym) = self.symtab.get(cur as usize) else {
                continue;
            };
            if sym.is_defined_global_or_weak() && self.sym_name(sym) == Some(name_bytes) {
                out.push(sym);
            }
        }
        out
    }

    /// `soinfo_elf_lookup(si, hash, name)` оригинала.
    pub fn lookup_by_hash(&self, hash: u32, name: &str) -> Option<&ElfSym> {
        self.lookup_candidates(hash, name).into_iter().next()
    }

    /// `dlsym_handle_lookup(si, name)` оригинала: хэш считается внутри.
    /// Ищет только в этом модуле, без зависимостей (TODO оригинала про BFS
    /// по дереву зависимостей здесь сохранён как поведение по умолчанию).
    pub fn lookup(&self, name: &str) -> Option<&ElfSym> {
        self.lookup_by_hash(elfhash(name), name)
    }

    /// Адрес символа: `st_value + base` (load bias), wrapping.
    pub fn address_of(&self, sym: &ElfSym) -> u64 {
        sym.st_value.wrapping_add(self.base)
    }

    /// `dlsym_weak` для одного модуля: адрес или `None` (= NULL в C,
    /// вызовший в оригинале при этом пишет в лог [`DYLSYM_WEAK_LOG_TAG`]).
    pub fn resolve(&self, name: &str) -> Option<u64> {
        self.lookup(name).map(|sym| self.address_of(sym))
    }
}

/// Свободная форма `soinfo_elf_lookup(si, hash, name)` из оригинала.
pub fn soinfo_elf_lookup<'a>(si: &'a SoInfo, hash: u32, name: &str) -> Option<&'a ElfSym> {
    si.lookup_by_hash(hash, name)
}

/// Свободная форма `dlsym_handle_lookup(si, name)` из оригинала.
pub fn dlsym_handle_lookup<'a>(si: &'a SoInfo, name: &str) -> Option<&'a ElfSym> {
    si.lookup(name)
}

/// Адрес по символу без модуля: `sym.st_value + base`.
pub const fn symbol_address(sym: &ElfSym, base: u64) -> u64 {
    sym.st_value.wrapping_add(base)
}

/// `dlsym_weak` в его табличной части: резолв имени внутри одного [`SoInfo`]
/// в адрес `st_value + base`; `None` соответствует NULL + лог в оригинале.
pub fn dlsym_weak_in(si: &SoInfo, symbol: &str) -> Option<u64> {
    si.resolve(symbol)
}

/// Ошибка резолва для вызывающих, которым нужен повод для лога
/// (оригинал: `__android_log_print(ERROR, "dlsym-weak", "Failed when looking up %s\n", symbol)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupFailure {
    pub tag: &'static str,
    pub symbol: String,
}

impl std::fmt::Display for LookupFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] Failed when looking up {}", self.tag, self.symbol)
    }
}

impl std::error::Error for LookupFailure {}

/// Резолвер слабых символов по непрозрачному хэндлу модуля.
///
/// Хэндл — `usize` (на Android это указатель `soinfo*`, приведённый к числу;
/// адрес символа возвращается тоже числом). Реализации:
///
/// - [`InMemoryResolver`] — реальный Tabellen-резолвер (тесты/симуляция);
/// - [`NativeWeakSymbolResolver`] — реальный `dlsym` по хэндлу `dlopen`
///   (Linux/desktop; хэндл `0` = `RTLD_DEFAULT`);
/// - [`AndroidWeakSymbolResolver`] — на Linux делегирует в `dlsym`,
///   на Android (`cfg(target_os = "android")`) — graceful `None`.
pub trait WeakSymbolResolver {
    /// Поиск символа только внутри указанного модуля (без BFS по
    /// зависимостям — как в оригинале). `Some(addr)` = `st_value + base`.
    fn lookup_handle(&self, handle: usize, symbol: &str) -> Option<u64>;

    /// Аналог C-функции `dlsym_weak(handle, symbol)`.
    fn dlsym_weak(&self, handle: usize, symbol: &str) -> Option<u64> {
        self.lookup_handle(handle, symbol)
    }

    /// Короткий алиас [`WeakSymbolResolver::dlsym_weak`].
    fn resolve(&self, handle: usize, symbol: &str) -> Option<u64> {
        self.dlsym_weak(handle, symbol)
    }

    fn resolve_or_err(&self, handle: usize, symbol: &str) -> Result<u64, LookupFailure> {
        self.dlsym_weak(handle, symbol).ok_or_else(|| LookupFailure {
            tag: DYLSYM_WEAK_LOG_TAG,
            symbol: symbol.to_owned(),
        })
    }
}

/// Свободная форма [`WeakSymbolResolver::resolve_or_err`].
pub fn resolve_weak_or_err<R: WeakSymbolResolver + ?Sized>(
    resolver: &R,
    handle: usize,
    symbol: &str,
) -> Result<u64, LookupFailure> {
    resolver.resolve_or_err(handle, symbol)
}

/// Резолвер поверх вручную собранных [`SoInfo`] (реальная логика оригинала).
#[derive(Debug, Clone, Default)]
pub struct InMemoryResolver {
    handles: HashMap<usize, SoInfo>,
}

/// Псевдоним подчёркивает назначение типа.
pub type InMemoryWeakSymbolResolver = InMemoryResolver;

impl InMemoryResolver {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, handle: usize, soinfo: SoInfo) {
        self.handles.insert(handle, soinfo);
    }

    pub fn with_module(handle: usize, soinfo: SoInfo) -> Self {
        let mut r = Self::new();
        r.register(handle, soinfo);
        r
    }

    pub fn soinfo(&self, handle: usize) -> Option<&SoInfo> {
        self.handles.get(&handle)
    }

    pub fn handles(&self) -> impl Iterator<Item = usize> + '_ {
        self.handles.keys().copied()
    }
}

impl WeakSymbolResolver for InMemoryResolver {
    fn lookup_handle(&self, handle: usize, symbol: &str) -> Option<u64> {
        self.handles.get(&handle)?.resolve(symbol)
    }
}

/// Флаг `dlopen`: ленивое разрешение символов (значение glibc/Linux/Android).
#[cfg(unix)]
pub const RTLD_LAZY: i32 = 1;
/// Флаг `dlopen`: разрешить все символы сразу (значение glibc/Linux/Android).
#[cfg(unix)]
pub const RTLD_NOW: i32 = 2;
/// Флаг `dlopen`: символы доступны зависимым объектам (glibc/Linux/Android).
#[cfg(unix)]
pub const RTLD_GLOBAL: i32 = 0x100;
/// Флаг `dlopen`: символы не экспортируются (glibc/Linux/Android).
#[cfg(unix)]
pub const RTLD_LOCAL: i32 = 0;
/// Хэндл `RTLD_DEFAULT` для [`NativeWeakSymbolResolver`]: поиск по глобальному
/// пространству символов (в терминах трейта — хэндл `0`).
#[cfg(unix)]
pub const RTLD_DEFAULT: usize = 0;

#[cfg(unix)]
#[cfg_attr(any(target_os = "linux", target_os = "android"), link(name="dl"))]
extern "C" {
    fn dlopen(filename: *const std::ffi::c_char, flag: std::ffi::c_int) -> *mut std::ffi::c_void;
    fn dlsym(handle: *mut std::ffi::c_void, symbol: *const std::ffi::c_char) -> *mut std::ffi::c_void;
    fn dlclose(handle: *mut std::ffi::c_void) -> std::ffi::c_int;
    fn dlerror() -> *mut std::ffi::c_char;
}

/// Нативный `dlopen`: открывает библиотеку и возвращает её хэндл
/// (NULL при ошибке или при `\0` внутри `path` — graceful, без паники).
/// На не-unix платформах всегда NULL. Пример: `dlopen_native("libm.so.6", RTLD_NOW)`.
pub fn dlopen_native(path: &str, flags: i32) -> *const std::ffi::c_void {
    #[cfg(unix)]
    {
        let Ok(c_path) = std::ffi::CString::new(path) else {
            return std::ptr::null();
        };
        // SAFETY: c_path жив и NUL-терминирован на время вызова.
        let p = unsafe { dlopen(c_path.as_ptr(), flags) };
        p as *const std::ffi::c_void
    }
    #[cfg(not(unix))]
    {
        let _ = (path, flags);
        std::ptr::null()
    }
}

/// Нативный libc `dlsym` по открытому [`dlopen_native`] хэндлу.
/// `handle == NULL` — это `RTLD_DEFAULT` (глобальный поиск), а не ошибка.
/// NULL возвращается при отсутствии символа / `\0` в имени / на не-unix.
pub fn dlsym_native(handle: *const std::ffi::c_void, symbol: &str) -> *const std::ffi::c_void {
    #[cfg(unix)]
    {
        let Ok(c_symbol) = std::ffi::CString::new(symbol) else {
            return std::ptr::null();
        };
        // SAFETY: c_symbol жив и NUL-терминирован; handle — результат
        // dlopen (или NULL = RTLD_DEFAULT) у вызывающего.
        let p = unsafe { dlsym(handle as *mut std::ffi::c_void, c_symbol.as_ptr()) };
        p as *const std::ffi::c_void
    }
    #[cfg(not(unix))]
    {
        let _ = (handle, symbol);
        std::ptr::null()
    }
}

/// Нативный `dlclose` по хэндлу [`dlopen_native`]. `true` = успех (0).
/// NULL-хэндл и не-unix платформы — graceful `false`.
pub fn dlclose_native(handle: *const std::ffi::c_void) -> bool {
    #[cfg(unix)]
    {
        if handle.is_null() {
            return false;
        }
        // SAFETY: handle — валидный результат dlopen у вызывающего.
        (unsafe { dlclose(handle as *mut std::ffi::c_void) }) == 0
    }
    #[cfg(not(unix))]
    {
        let _ = handle;
        false
    }
}

/// Текст последней ошибки `dlerror` (сбрасывает её, как libc);
/// `None`, если ошибок не было / не-unix. Диагностика для вызывающего.
pub fn dlerror_string() -> Option<String> {
    #[cfg(unix)]
    {
        // SAFETY: dlerror возвращает валидный C-строковый указатель или NULL.
        let p = unsafe { dlerror() };
        if p.is_null() {
            None
        } else {
            Some(
                unsafe { std::ffi::CStr::from_ptr(p) }
                    .to_string_lossy()
                    .into_owned(),
            )
        }
    }
    #[cfg(not(unix))]
    {
        None
    }
}

/// Свободная `dlsym_weak(handle, symbol)` из `dlsym-weak.h`.
///
/// Linux/desktop (и все не-Android платформы): реальный `dlsym` по
/// хэндлу [`dlopen_native`] — динамический линкер сам разрешает
/// weak-символы (GLOBAL/WEAK-приоритет и пропуск UNDEF делает он).
/// Android (`cfg(target_os = "android")`): ручной обход таблиц bionic
/// `soinfo` не воспроизводится (версионный layout) — graceful NULL
/// без паники; вызывающий через резолвер получит [`LookupFailure`].
/// Табличная часть оригинала — [`dlsym_weak_in`] / [`InMemoryResolver`].
pub fn dlsym_weak(handle: *const std::ffi::c_void, symbol: &str) -> *const std::ffi::c_void {
    #[cfg(target_os = "android")]
    {
        let _ = (handle, symbol);
        std::ptr::null()
    }
    #[cfg(not(target_os = "android"))]
    {
        dlsym_native(handle, symbol)
    }
}

/// Нативный резолвер поверх настоящего `dlsym` (Linux/desktop):
/// трейтовый `handle` — это `usize(handle)` от [`dlopen_native`],
/// `0` = [`RTLD_DEFAULT`]. Реально вызывает libc `dlsym`; результат —
/// адрес символа, `None` при отсутствии/`\0` в имени/не-unix.
#[derive(Debug, Clone, Copy, Default)]
pub struct NativeWeakSymbolResolver;

/// Псевдоним: этот резолвер и есть Linux/desktop реализация трейта.
pub type LinuxWeakSymbolResolver = NativeWeakSymbolResolver;

impl NativeWeakSymbolResolver {
    /// `dlopen(path, flags)` хэндлом для трейта; `None` при ошибке/не-unix.
    pub fn open(path: &str, flags: i32) -> Option<usize> {
        let p = dlopen_native(path, flags);
        if p.is_null() {
            None
        } else {
            Some(p as usize)
        }
    }

    /// `dlclose` хэндла от [`NativeWeakSymbolResolver::open`]; `true` = успех.
    pub fn close(handle: usize) -> bool {
        dlclose_native(handle as *const std::ffi::c_void)
    }

    /// Прямой `dlsym` по трейтовому хэндлу (та же логика, что у трейта).
    pub fn lookup(&self, handle: usize, symbol: &str) -> Option<u64> {
        <Self as WeakSymbolResolver>::lookup_handle(self, handle, symbol)
    }
}

impl WeakSymbolResolver for NativeWeakSymbolResolver {
    fn lookup_handle(&self, handle: usize, symbol: &str) -> Option<u64> {
        #[cfg(unix)]
        {
            let p = dlsym_native(handle as *const std::ffi::c_void, symbol);
            if p.is_null() {
                None
            } else {
                Some(p as usize as u64)
            }
        }
        #[cfg(not(unix))]
        {
            let _ = (handle, symbol);
            None
        }
    }
}

/// Android-резолвер поверх `soinfo` bionic — в исходном API.
///
/// Вне Android (Linux/desktop) делегирует в настоящий `dlsym`:
/// ручной обход `soinfo` там не нужен, линкер glibc разрешает
/// weak-символы сам. На Android (`cfg(target_os = "android")`)
/// версионный layout таблиц bionic не воспроизводится, поэтому
/// graceful `None` (через `resolve_or_err` — [`LookupFailure`
/// с тэгом [`DYLSYM_WEAK_LOG_TAG`]), без паники и без UB-чтения чужих таблиц.
#[derive(Debug, Clone, Copy, Default)]
pub struct AndroidWeakSymbolResolver;

impl WeakSymbolResolver for AndroidWeakSymbolResolver {
    fn lookup_handle(&self, handle: usize, symbol: &str) -> Option<u64> {
        #[cfg(target_os = "android")]
        {
            let _ = (handle, symbol);
            None
        }
        #[cfg(not(target_os = "android"))]
        {
            NativeWeakSymbolResolver.lookup_handle(handle, symbol)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Собирает SoInfo с одним бакетом (nbucket=1): bucket[0] -> первый
    // символ, дальше цепочка chain в порядке записи (0 = конец).
    // entries: (имя, bind, shndx, st_value)
    fn build(entries: &[(&str, u8, u16, u64)], base: u64) -> SoInfo {
        let mut strtab: Vec<u8> = vec![0];
        let mut symtab: Vec<ElfSym> = vec![ElfSym::default()]; // индекс 0 — null-символ
        for (name, bind, shndx, value) in entries {
            let off = strtab.len() as u32;
            strtab.extend_from_slice(name.as_bytes());
            strtab.push(0);
            symtab.push(ElfSym::new(off, *bind, 0, *shndx, *value));
        }
        let n = symtab.len() as u32;
        let mut chain = vec![0u32; symtab.len()];
        for i in 1..symtab.len() {
            chain[i] = if (i as u32) + 1 < n { (i as u32) + 1 } else { 0 };
        }
        // bucket[0] -> индекс 1 (первая запись), если записи есть.
        let head = if symtab.len() > 1 { 1 } else { 0 };
        SoInfo {
            symtab,
            strtab,
            bucket: vec![head],
            chain,
            base,
        }
    }

    #[test]
    fn elfhash_empty_and_small() {
        assert_eq!(elfhash(""), 0);
        assert_eq!(elfhash_bytes(b""), 0);
        // "a": h = 97, g = 0.
        assert_eq!(elfhash("a"), 97);
        // "ab": h = (97 << 4) + 98 = 1650.
        assert_eq!(elfhash("ab"), 1650);
        assert_eq!(elfhash_bytes(&[0xff]), 255);
    }

    #[test]
    fn elfhash_stops_at_nul_and_wraps() {
        assert_eq!(elfhash_cstr(b"ab\0cd"), elfhash("ab"));
        assert_eq!(elfhash_bytes(b"\0ab"), 0);
        // Длинная строка: не паникует в debug (wrapping), детерминирована.
        let long = "a".repeat(10_000);
        assert_eq!(elfhash(&long), elfhash(&long));
        // Высокий нибл занят -> ветка с g (h ^= g; h ^= g >> 24) не паникует.
        let hi = elfhash("\u{ff}aaaa");
        assert_eq!(hi, elfhash("\u{ff}aaaa"));
    }

    #[test]
    fn bucket_index_modulo() {
        assert_eq!(bucket_index(0, 16), Some(0));
        assert_eq!(bucket_index(17, 16), Some(1));
        assert_eq!(bucket_index(123, 1), Some(0));
        assert_eq!(bucket_index(123, 0), None);
    }

    #[test]
    fn bind_and_type_split() {
        let s = ElfSym::from_info(0, (STB_WEAK << 4) | 2, 1, 0x1000);
        assert_eq!(s.bind(), STB_WEAK);
        assert_eq!(s.typ(), 2);
        assert!(s.is_defined_global_or_weak());
        assert_eq!(elf_st_bind(0x12), 1);
        assert_eq!(elf_st_type(0x12), 2);
    }

    #[test]
    fn lookup_first_defined_in_chain_order() {
        // LOCAL с тем же именем — пропущен; WEAK UNDEF — пропущен;
        // дальше WEAK определён раньше GLOBAL -> побеждает он (порядок цепочки).
        let si = build(
            &[
                ("puts", STB_LOCAL, 1, 0x1111),
                ("puts", STB_WEAK, SHN_UNDEF, 0x2222),
                ("puts", STB_WEAK, 3, 0x3333),
                ("puts", STB_GLOBAL, 4, 0x4444),
            ],
            0x7000_0000,
        );
        assert_eq!(si.lookup("puts").map(|s| s.st_value), Some(0x3333));
        assert_eq!(si.resolve("puts"), Some(0x7000_3333));
        // Итератор кандидатов: оба определённых, в порядке цепочки, без дублей.
        let cands: Vec<u64> = si
            .lookup_candidates(elfhash("puts"), "puts")
            .iter()
            .map(|s| s.st_value)
            .collect();
        assert_eq!(cands, vec![0x3333, 0x4444]);
        // Свободные формы оригинала согласованы.
        assert_eq!(
            soinfo_elf_lookup(&si, elfhash("puts"), "puts").map(|s| s.st_value),
            Some(0x3333)
        );
        assert_eq!(dlsym_handle_lookup(&si, "puts").map(|s| s.st_value), Some(0x3333));
        assert_eq!(dlsym_weak_in(&si, "puts"), Some(0x7000_3333));
        assert_eq!(symbol_address(&si.symtab[3], si.base), 0x7000_3333);
    }

    #[test]
    fn lookup_misses() {
        let si = build(&[("puts", STB_GLOBAL, 1, 0x10)], 0);
        assert_eq!(si.lookup("printf"), None);
        assert_eq!(si.resolve("printf"), None);
        // Пустое имя / частичное совпадение — не strcmp-равенство.
        assert_eq!(si.lookup(""), None);
        assert_eq!(si.lookup("put"), None);
        assert_eq!(si.lookup("putsx"), None);
    }

    #[test]
    fn lookup_undef_and_local_only_misses() {
        let si = build(
            &[
                ("f", STB_GLOBAL, SHN_UNDEF, 0x10),
                ("g", STB_LOCAL, 2, 0x20),
            ],
            0x1000,
        );
        assert_eq!(si.resolve("f"), None);
        assert_eq!(si.resolve("g"), None);
    }

    #[test]
    fn malformed_tables_do_not_panic_or_hang() {
        // nbucket == 0.
        let mut si = build(&[("puts", STB_GLOBAL, 1, 0x10)], 0);
        si.bucket.clear();
        assert_eq!(si.lookup("puts"), None);
        // Битый chain: выход за symtab.
        let mut si = build(&[("puts", STB_GLOBAL, 1, 0x10)], 0);
        si.chain[1] = 999;
        // puts сам валиден и первый -> найден; битый хвост не мешает.
        assert_eq!(si.resolve("puts"), Some(0x10));
        // Цикл в цепочке без подходящего символа -> None, а не зависание.
        let mut si = build(&[("other", STB_GLOBAL, 1, 0x10)], 0);
        si.chain[1] = 1;
        assert_eq!(si.resolve("puts"), None);
        // st_name вне strtab.
        let mut si = build(&[("puts", STB_GLOBAL, 1, 0x10)], 0);
        si.symtab[1].st_name = 10_000;
        assert_eq!(si.resolve("puts"), None);
    }

    #[test]
    fn resolver_by_handle_and_error_tag() {
        let si = build(&[("puts", STB_WEAK, 1, 0x42)], 0x1000);
        let r = InMemoryResolver::with_module(0xAAAA, si);
        assert_eq!(r.dlsym_weak(0xAAAA, "puts"), Some(0x1042));
        assert_eq!(r.resolve(0xAAAA, "puts"), Some(0x1042));
        assert_eq!(r.dlsym_weak(0xBBBB, "puts"), None);
        let err = r.resolve_or_err(0xAAAA, "nope").unwrap_err();
        assert_eq!(err.tag, DYLSYM_WEAK_LOG_TAG);
        assert_eq!(err.symbol, "nope");
        assert!(err.to_string().contains("nope"));
        assert_eq!(resolve_weak_or_err(&r, 0xAAAA, "puts").unwrap(), 0x1042);
    }

    #[cfg(unix)]
    #[test]
    fn native_dlopen_dlsym_real() {
        // Настоящий dlopen/dlsym по libm: резолв, промах, \0 в имени, close.
        let h = dlopen_native("libm.so.6", RTLD_NOW);
        assert!(!h.is_null(), "dlopen libm.so.6: {:?}", dlerror_string());
        let cos = dlsym_native(h, "cos");
        assert!(!cos.is_null());
        // Свободная dlsym_weak на Linux — тот же настоящий dlsym.
        assert_eq!(dlsym_weak(h, "cos"), cos);
        assert!(dlsym_native(h, "definitely_missing_symbol_w3b072").is_null());
        assert!(dlsym_native(h, "cos\0junk").is_null());
        assert!(dlopen_native("no_such_lib_w3b072.so", RTLD_NOW).is_null());

        // Трейт поверх usize-хэндла: Native и (на Linux) Android резолверы.
        let hu = h as usize;
        let expect = Some(cos as usize as u64);
        assert_eq!(NativeWeakSymbolResolver.dlsym_weak(hu, "cos"), expect);
        assert_eq!(NativeWeakSymbolResolver.resolve(hu, "cos"), expect);
        assert_eq!(AndroidWeakSymbolResolver.dlsym_weak(hu, "cos"), expect);
        assert_eq!(
            resolve_weak_or_err(&NativeWeakSymbolResolver, hu, "cos").unwrap(),
            cos as usize as u64
        );
        let err = NativeWeakSymbolResolver
            .resolve_or_err(hu, "definitely_missing_symbol_w3b072")
            .unwrap_err();
        assert_eq!(err.tag, DYLSYM_WEAK_LOG_TAG);
        assert_eq!(err.symbol, "definitely_missing_symbol_w3b072");

        // RTLD_DEFAULT (NULL-хэндл / трейтовый 0): глобальный поиск libc.
        assert!(!dlsym_native(std::ptr::null(), "puts").is_null());
        assert!(NativeWeakSymbolResolver.dlsym_weak(RTLD_DEFAULT, "puts").is_some());

        // open/close хелперы резолвера.
        let h2 = NativeWeakSymbolResolver::open("libm.so.6", RTLD_NOW).unwrap();
        assert!(NativeWeakSymbolResolver.lookup(h2, "sqrt").is_some());
        assert!(NativeWeakSymbolResolver::close(h2));

        assert!(dlclose_native(h));
        assert!(!dlclose_native(std::ptr::null()));
    }

    #[test]
    fn empty_module_misses() {
        let si = SoInfo::default();
        assert_eq!(si.nbucket(), 0);
        assert_eq!(si.resolve("puts"), None);
    }
}
