//! W3-B073 — порт `engine/platform/android/linker.h` (202 строки).
//!
//! Android-only заголовок bionic-линкера: целиком под `#ifdef __ANDROID__`,
//! подключает `<unistd.h>`, `<sys/types.h>`, `<elf.h>`, `<sys/exec_elf.h>`,
//! `<link.h>`. На не-Android хосте ни типов, ни символов оригинала нет;
//! здесь все типы — `repr(C)`-зеркала, свободные функции — `extern "C"`-
//! объявления (см. NEEDS в `SUMMARY.md` про C++-манглинг оригинала).
//!
//! Граница порта (PASS 1):
//! - Типы/константы/структуры — точно по C, включая условные поля
//!   `soinfo` по `__LP64__` / `USE_RELA` / `__arm__` / `__mips__`:
//!   они выражены через `cfg(target_pointer_width)` / `cfg(target_arch)`
//!   на полях единственной структуры [`Soinfo`] (как макросы в оригинале),
//!   поэтому layout следует за целевой платформой, как в C.
//! - dedup (локальные минимальные копии, помечены в коде):
//!   ELF-типы (`ElfPhdr`/`ElfDyn`/`ElfSym`/`ElfRel`/`ElfRela`/`ElfAddr`)
//!   из `<elf.h>` — конкретные `Elf32*`/`Elf64*` рядом, адаптивный
//!   алиас выбирается по ширине указателя цели;
//!   `PAGE_SIZE`/`PAGE_MASK` — из `<unistd.h>` (в этом файле не заданы).
//! - Android-only refs (функции линкера, `libdl_info`, методы
//!   `soinfo::Call*`): REALIZATION — под
//!   `#[cfg(target_os = "android")]` extern-объявления с реальными
//!   сигнатурами; на десктопе методы `Call*` — graceful neutral
//!   no-op (ничего не вызывают, не падают; см. `impl Soinfo`).
//! - `struct r_debug` в оригинале под `#if 0` — перенесён как есть
//!   ([`RDebug`]) и помечен отключённым в оригинале.
//! - `linker_function_t` в полях `init_func`/`fini_func`/`r_brk`:
//!   `Option<...>` (None = NULL в C), размер/выравнивание не меняются.

use std::os::raw::{c_char, c_int, c_uint, c_void};

// ───────────────────────── page helpers (<unistd.h>, dedup) ─────────────────────────

/// dedup: `PAGE_SIZE` из `<unistd.h>` (в `linker.h` не определена).
/// Классический Android — 4096; 16K-страничные устройства — NEEDS.
pub const PAGE_SIZE: usize = 4096;
/// dedup: `PAGE_MASK` из `<unistd.h>`.
pub const PAGE_MASK: usize = !(PAGE_SIZE - 1);

/// `PAGE_START(x)` — адрес страницы, содержащей `x`.
pub const fn page_start(x: usize) -> usize {
    x & PAGE_MASK
}

/// `PAGE_OFFSET(x)` — смещение `x` внутри своей страницы.
pub const fn page_offset(x: usize) -> usize {
    x & !PAGE_MASK
}

/// `PAGE_END(x)` — начало следующей страницы после `x`
/// (если `x` сам в начале страницы — он же; та же формула, что в C,
/// сложение — wrapping, как беззнаковое в C).
pub const fn page_end(x: usize) -> usize {
    page_start(x.wrapping_add(PAGE_SIZE - 1))
}

// ───────────────────────── dedup: ELF-типы из <elf.h>/<sys/exec_elf.h> ─────────────────────────

/// dedup: `Elf_Addr` — адрес в ELF (ширина следует за указателем цели).
#[cfg(target_pointer_width = "64")]
pub type ElfAddr = u64;
#[cfg(not(target_pointer_width = "64"))]
pub type ElfAddr = u32;
/// dedup: `Elf64_Addr`.
pub type Elf64Addr = u64;
/// dedup: `Elf32_Addr`.
pub type Elf32Addr = u32;

/// dedup: `Elf64_Phdr` (`<elf.h>`), поля — порядок 64-битной записи.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Elf64Phdr {
    pub p_type: u32,
    pub p_flags: u32,
    pub p_offset: u64,
    pub p_vaddr: u64,
    pub p_paddr: u64,
    pub p_filesz: u64,
    pub p_memsz: u64,
    pub p_align: u64,
}

/// dedup: `Elf32_Phdr` (`<elf.h>`), поля — порядок 32-битной записи.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Elf32Phdr {
    pub p_type: u32,
    pub p_offset: u32,
    pub p_vaddr: u32,
    pub p_paddr: u32,
    pub p_filesz: u32,
    pub p_memsz: u32,
    pub p_flags: u32,
    pub p_align: u32,
}

/// dedup: `Elf_Phdr` — адаптивный алиас по ширине указателя цели.
#[cfg(target_pointer_width = "64")]
pub type ElfPhdr = Elf64Phdr;
#[cfg(not(target_pointer_width = "64"))]
pub type ElfPhdr = Elf32Phdr;
#[allow(non_camel_case_types)]
pub type Elf_Phdr = ElfPhdr;

/// dedup: `Elf64_Dyn`. В C — `union { d_val; d_ptr; } d_un`; здесь union
/// свёрнут в поле `d_val` (та же память, меньшая часть API).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Elf64Dyn {
    pub d_tag: i64,
    pub d_val: u64,
}

/// dedup: `Elf32_Dyn` (union `d_un` свёрнут в `d_val`, как у 64-битной).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Elf32Dyn {
    pub d_tag: i32,
    pub d_val: u32,
}

/// dedup: `Elf_Dyn` — адаптивный алиас по ширине указателя цели.
#[cfg(target_pointer_width = "64")]
pub type ElfDyn = Elf64Dyn;
#[cfg(not(target_pointer_width = "64"))]
pub type ElfDyn = Elf32Dyn;
#[allow(non_camel_case_types)]
pub type Elf_Dyn = ElfDyn;

/// dedup: `Elf64_Sym` (`<elf.h>`), порядок полей 64-битной записи.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Elf64Sym {
    pub st_name: u32,
    pub st_info: u8,
    pub st_other: u8,
    pub st_shndx: u16,
    pub st_value: u64,
    pub st_size: u64,
}

/// dedup: `Elf32_Sym` (`<elf.h>`), порядок полей 32-битной записи.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Elf32Sym {
    pub st_name: u32,
    pub st_value: u32,
    pub st_size: u32,
    pub st_info: u8,
    pub st_other: u8,
    pub st_shndx: u16,
}

/// dedup: `Elf_Sym` — адаптивный алиас по ширине указателя цели.
#[cfg(target_pointer_width = "64")]
pub type ElfSym = Elf64Sym;
#[cfg(not(target_pointer_width = "64"))]
pub type ElfSym = Elf32Sym;
#[allow(non_camel_case_types)]
pub type Elf_Sym = ElfSym;

/// dedup: `Elf64_Rela`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Elf64Rela {
    pub r_offset: u64,
    pub r_info: u64,
    pub r_addend: i64,
}

/// dedup: `Elf32_Rela`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Elf32Rela {
    pub r_offset: u32,
    pub r_info: u32,
    pub r_addend: i32,
}

/// dedup: `Elf_Rela` — адаптивный алиас по ширине указателя цели.
#[cfg(target_pointer_width = "64")]
pub type ElfRela = Elf64Rela;
#[cfg(not(target_pointer_width = "64"))]
pub type ElfRela = Elf32Rela;
#[allow(non_camel_case_types)]
pub type Elf_Rela = ElfRela;

/// dedup: `Elf64_Rel`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Elf64Rel {
    pub r_offset: u64,
    pub r_info: u64,
}

/// dedup: `Elf32_Rel`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Elf32Rel {
    pub r_offset: u32,
    pub r_info: u32,
}

/// dedup: `Elf_Rel` — адаптивный алиас по ширине указателя цели.
#[cfg(target_pointer_width = "64")]
pub type ElfRel = Elf64Rel;
#[cfg(not(target_pointer_width = "64"))]
pub type ElfRel = Elf32Rel;
#[allow(non_camel_case_types)]
pub type Elf_Rel = ElfRel;

// ───────────────────────── link_map_t / r_debug ─────────────────────────

/// `struct link_map_t` — magic-структура, которую знает GDB.
/// Поля — 1-в-1; все указатели могут быть NULL (список/без имени).
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct LinkMapT {
    pub l_addr: usize,
    pub l_name: *mut c_char,
    pub l_ld: usize,
    pub l_next: *mut LinkMapT,
    pub l_prev: *mut LinkMapT,
}
#[allow(non_camel_case_types)]
pub type link_map_t = LinkMapT;

impl Default for LinkMapT {
    fn default() -> Self {
        LinkMapT {
            l_addr: 0,
            l_name: std::ptr::null_mut(),
            l_ld: 0,
            l_next: std::ptr::null_mut(),
            l_prev: std::ptr::null_mut(),
        }
    }
}
impl LinkMapT {
    pub fn new() -> LinkMapT {
        LinkMapT::default()
    }
    pub fn has_next(&self) -> bool {
        !self.l_next.is_null()
    }
    pub fn has_prev(&self) -> bool {
        !self.l_prev.is_null()
    }
}

/// Значения `r_debug->r_state` в оригинале — анонимный enum (стр. 61–65).
pub const RT_CONSISTENT: i32 = 0;
pub const RT_ADD: i32 = 1;
pub const RT_DELETE: i32 = 2;

/// `r_debug->r_state` как enum, дискриминанты = `RT_*` выше.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum RDebugState {
    Consistent = RT_CONSISTENT,
    Add = RT_ADD,
    Delete = RT_DELETE,
}
impl Default for RDebugState {
    fn default() -> Self {
        RDebugState::Consistent
    }
}
impl RDebugState {
    pub fn from_i32(v: i32) -> Option<RDebugState> {
        match v {
            RT_CONSISTENT => Some(RDebugState::Consistent),
            RT_ADD => Some(RDebugState::Add),
            RT_DELETE => Some(RDebugState::Delete),
            _ => None,
        }
    }
}

/// `struct r_debug` — в оригинале под `#if 0` (стр. 66–74), т.е. не
/// компилируется; перенесён для полноты GDB-контракта.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct RDebug {
    pub r_version: i32,
    pub r_map: *mut LinkMapT,
    pub r_brk: Option<LinkerFunctionT>,
    pub r_state: i32,
    pub r_ldbase: usize,
}
#[allow(non_camel_case_types)]
pub type r_debug = RDebug;

impl Default for RDebug {
    fn default() -> Self {
        RDebug {
            r_version: 0,
            r_map: std::ptr::null_mut(),
            r_brk: None,
            r_state: RT_CONSISTENT,
            r_ldbase: 0,
        }
    }
}

// ───────────────────────── флаги / длины ─────────────────────────

pub const FLAG_LINKED: c_uint = 0x0000_0001;
/// The main executable.
pub const FLAG_EXE: c_uint = 0x0000_0004;
/// The linker itself.
pub const FLAG_LINKER: c_uint = 0x0000_0010;

pub const SOINFO_NAME_LEN: usize = 128;

/// `USE_RELA`: в оригинале `#define USE_RELA 1` только при `__LP64__`
/// (Android: REL для 32 бит, RELA для 64 бит). Здесь — bool-константа
/// под тот же гейт, что и поля `plt_rela`/`plt_rel` в [`Soinfo`].
pub const USE_RELA: bool = cfg!(target_pointer_width = "64");

/// `typedef void (*linker_function_t)();` — конструктор/деструктор библиотеки.
pub type LinkerFunctionT = unsafe extern "C" fn();
#[allow(non_camel_case_types)]
pub type linker_function_t = LinkerFunctionT;

// ───────────────────────── soinfo ─────────────────────────

/// `struct soinfo` — описание загруженного модуля в bionic-линкере.
/// Поля и порядок — 1-в-1; условные блоки оригинала:
///
/// - `unused1` / `unused2` / `unused3` — `#ifndef __LP64__`;
/// - `plt_got` — `#if !defined(__LP64__)`;
/// - `plt_rela`/`rela` (`USE_RELA`) vs `plt_rel`/`rel` — `#if defined(USE_RELA)`;
/// - `ARM_exidx`/`ARM_exidx_count` — `#if defined(__arm__)`;
///   `mips_*` — `#elif defined(__mips__)`;
/// - `has_text_relocations` — `#if !defined(__LP64__)`.
///
/// Здесь `__LP64__` ≡ `target_pointer_width = "64"`, `__arm__` ≡
/// `target_arch = "arm"`, `__mips__` ≡ `target_arch = "mips" | "mips64"`.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
#[allow(non_snake_case)]
pub struct Soinfo {
    pub name: [c_char; SOINFO_NAME_LEN],
    pub phdr: *const ElfPhdr,
    pub phnum: usize,
    pub entry: ElfAddr,
    pub base: ElfAddr,
    pub size: c_uint,

    #[cfg(not(target_pointer_width = "64"))]
    pub unused1: u32, // DO NOT USE, maintained for compatibility.

    pub dynamic: *mut ElfDyn,

    #[cfg(not(target_pointer_width = "64"))]
    pub unused2: u32, // DO NOT USE, maintained for compatibility
    #[cfg(not(target_pointer_width = "64"))]
    pub unused3: u32, // DO NOT USE, maintained for compatibility

    pub next: *mut Soinfo,
    pub flags: c_uint,

    pub strtab: *const c_char,
    pub symtab: *mut ElfSym,

    pub nbucket: usize,
    pub nchain: usize,
    pub bucket: *mut c_uint,
    pub chain: *mut c_uint,

    #[cfg(not(target_pointer_width = "64"))]
    pub plt_got: *mut c_uint,

    #[cfg(target_pointer_width = "64")]
    pub plt_rela: *mut ElfRela,
    #[cfg(target_pointer_width = "64")]
    pub plt_rela_count: usize,
    #[cfg(target_pointer_width = "64")]
    pub rela: *mut ElfRela,
    #[cfg(target_pointer_width = "64")]
    pub rela_count: usize,

    #[cfg(not(target_pointer_width = "64"))]
    pub plt_rel: *mut ElfRel,
    #[cfg(not(target_pointer_width = "64"))]
    pub plt_rel_count: usize,
    #[cfg(not(target_pointer_width = "64"))]
    pub rel: *mut ElfRel,
    #[cfg(not(target_pointer_width = "64"))]
    pub rel_count: usize,

    pub preinit_array: *mut LinkerFunctionT,
    pub preinit_array_count: usize,

    pub init_array: *mut LinkerFunctionT,
    pub init_array_count: usize,
    pub fini_array: *mut LinkerFunctionT,
    pub fini_array_count: usize,

    pub init_func: Option<LinkerFunctionT>,
    pub fini_func: Option<LinkerFunctionT>,

    #[cfg(target_arch = "arm")]
    pub ARM_exidx: *mut c_uint,
    #[cfg(target_arch = "arm")]
    pub ARM_exidx_count: usize,

    #[cfg(any(target_arch = "mips", target_arch = "mips64"))]
    pub mips_symtabno: c_uint,
    #[cfg(any(target_arch = "mips", target_arch = "mips64"))]
    pub mips_local_gotno: c_uint,
    #[cfg(any(target_arch = "mips", target_arch = "mips64"))]
    pub mips_gotsym: c_uint,

    pub ref_count: usize,
    pub link_map: LinkMapT,

    pub constructors_called: bool,

    /// When you read a virtual address from the ELF file, add this
    /// value to get the corresponding address in the process' address space.
    pub load_bias: ElfAddr,

    #[cfg(not(target_pointer_width = "64"))]
    pub has_text_relocations: bool,
    pub has_DT_SYMBOLIC: bool,
}
#[allow(non_camel_case_types)]
pub type soinfo = Soinfo;

impl Default for Soinfo {
    /// Нулевая структура: все указатели NULL, `Option<fn>` = None,
    /// `bool` = false — валидные значения для каждого поля `repr(C)`.
    fn default() -> Self {
        // SAFETY: Soinfo содержит только сырые указатели, plain-data
        // массивы/числа, `bool` (0 = false) и `Option<extern fn>`
        // (нулевой указатель = None за счёт niche у fn-указателей).
        unsafe { std::mem::zeroed() }
    }
}

// ───────────────────────── REALIZATION: Android-only Call* ─────────────────────────
//
// `soinfo::Call*` в оригинале — C++-методы bionic-линкера (стр. 174–180
// `linker.h`): `void CallConstructors()`, `void CallDestructors()`,
// `void CallPreInitConstructors()`,
// `void CallArray(const char*, linker_function_t*, size_t, bool)`,
// `void CallFunction(const char*, linker_function_t)`.
// REALIZATION: под `#[cfg(target_os = "android")]` — extern-объявления
// с теми же сигнатурами (`this` = `*mut Soinfo` первым аргументом);
// имена `soinfo_Call*` — shim-имена этого крейта: настоящие символы
// bionic имеют C++-манглинг и не экспортируются как `extern "C"`
// (см. NEEDS про манглинг в SUMMARY.md). На десктопе блок не
// компилируется, методы `Call*` ниже — graceful neutral no-op.
#[cfg(target_os = "android")]
extern "C" {
    fn soinfo_CallConstructors(this: *mut Soinfo);
    fn soinfo_CallDestructors(this: *mut Soinfo);
    fn soinfo_CallPreInitConstructors(this: *mut Soinfo);
    fn soinfo_CallArray(
        this: *mut Soinfo,
        array_name: *const c_char,
        functions: *mut LinkerFunctionT,
        count: usize,
        reverse: bool,
    );
    fn soinfo_CallFunction(
        this: *mut Soinfo,
        function_name: *const c_char,
        function: LinkerFunctionT,
    );
}

impl Soinfo {
    pub fn new() -> Soinfo {
        Soinfo::default()
    }

    /// Имя модуля: байты `name` до первого NUL (или весь буфер).
    pub fn name_bytes(&self) -> &[c_char] {
        let end = self
            .name
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(self.name.len());
        &self.name[..end]
    }

    /// Имя модуля как строка (lossy UTF-8, как чтение C-строки побайтно).
    pub fn name_lossy(&self) -> String {
        let bytes: Vec<u8> = self.name_bytes().iter().map(|&c| c as u8).collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    pub fn has_flag(&self, flag: c_uint) -> bool {
        self.flags & flag != 0
    }
    pub fn is_linked(&self) -> bool {
        self.has_flag(FLAG_LINKED)
    }
    pub fn is_exe(&self) -> bool {
        self.has_flag(FLAG_EXE)
    }
    pub fn is_linker(&self) -> bool {
        self.has_flag(FLAG_LINKER)
    }

    /// `vaddr + load_bias` (wrapping), как описано у поля `load_bias`.
    pub fn translate_addr(&self, vaddr: ElfAddr) -> ElfAddr {
        vaddr.wrapping_add(self.load_bias)
    }

    /// `soinfo::CallConstructors()` — приватный метод C++ линкера.
    ///
    /// REALIZATION: Android — реальный extern-вызов
    /// `soinfo_CallConstructors(self)`; десктоп — graceful neutral
    /// no-op: конструкторы не вызываются, `constructors_called`
    /// не меняется, паники нет.
    pub fn call_constructors(&mut self) {
        #[cfg(target_os = "android")]
        unsafe {
            soinfo_CallConstructors(self as *mut Soinfo);
        }
        #[cfg(not(target_os = "android"))]
        {
            // graceful neutral: bionic-линкера на десктопе нет.
        }
    }
    /// `soinfo::CallDestructors()` — приватный метод C++ линкера.
    ///
    /// REALIZATION: Android — `soinfo_CallDestructors(self)`;
    /// десктоп — graceful neutral no-op (см. `call_constructors`).
    pub fn call_destructors(&mut self) {
        #[cfg(target_os = "android")]
        unsafe {
            soinfo_CallDestructors(self as *mut Soinfo);
        }
        #[cfg(not(target_os = "android"))]
        {
            // graceful neutral: bionic-линкера на десктопе нет.
        }
    }
    /// `soinfo::CallPreInitConstructors()` — приватный метод C++ линкера.
    ///
    /// REALIZATION: Android — `soinfo_CallPreInitConstructors(self)`;
    /// десктоп — graceful neutral no-op (см. `call_constructors`).
    pub fn call_pre_init_constructors(&mut self) {
        #[cfg(target_os = "android")]
        unsafe {
            soinfo_CallPreInitConstructors(self as *mut Soinfo);
        }
        #[cfg(not(target_os = "android"))]
        {
            // graceful neutral: bionic-линкера на десктопе нет.
        }
    }
    /// `soinfo::CallArray(...)` — C++ `private:` в оригинале; здесь
    /// `pub` только чтобы метод был в API.
    ///
    /// REALIZATION: Android — `soinfo_CallArray(self, array_name,
    /// functions, count, reverse)` с реальной сигнатурой оригинала;
    /// десктоп — graceful neutral no-op: ни один `functions[i]`
    /// не вызывается.
    pub fn call_array(
        &mut self,
        _array_name: *const c_char,
        _functions: *mut LinkerFunctionT,
        _count: usize,
        _reverse: bool,
    ) {
        #[cfg(target_os = "android")]
        unsafe {
            soinfo_CallArray(
                self as *mut Soinfo,
                _array_name,
                _functions,
                _count,
                _reverse,
            );
        }
        #[cfg(not(target_os = "android"))]
        {
            // graceful neutral: bionic-линкера на десктопе нет.
            let _ = (_array_name, _functions, _count, _reverse);
        }
    }
    /// `soinfo::CallFunction(...)` — C++ `private:` в оригинале.
    ///
    /// REALIZATION: Android — `soinfo_CallFunction(self,
    /// function_name, function)`; десктоп — graceful neutral no-op:
    /// `function` не вызывается.
    pub fn call_function(&mut self, _function_name: *const c_char, _function: LinkerFunctionT) {
        #[cfg(target_os = "android")]
        unsafe {
            soinfo_CallFunction(self as *mut Soinfo, _function_name, _function);
        }
        #[cfg(not(target_os = "android"))]
        {
            // graceful neutral: bionic-линкера на десктопе нет.
            let _ = (_function_name, _function);
        }
    }
}

// ───────────────────────── extern (Android-only) ─────────────────────────
//
// Оригинал — C++-заголовок: все символы, кроме явно `extern "C"`
// `notify_gdb_of_libraries`, имеют C++ linkage (манглинг вида
// `_Z...`). Объявления ниже — `extern "C"`: имена сохранены, символы
// совпадут только у `notify_gdb_of_libraries`; остальные требуют
// link_name/манглинга конкретной Android-версии (см. SUMMARY NEEDS).
// Вызывающих обязаны оборачивать вызовы в `unsafe`, как в C.

#[allow(non_snake_case)]
extern "C" {
    /// `extern soinfo libdl_info;`
    pub static mut libdl_info: Soinfo;
    pub fn do_android_update_LD_LIBRARY_PATH(ld_library_path: *const c_char);
    pub fn do_dlopen(name: *const c_char, flags: c_int) -> *mut Soinfo;
    pub fn do_dlclose(si: *mut Soinfo) -> c_int;
    pub fn dlsym_linear_lookup(
        name: *const c_char,
        found: *mut *mut Soinfo,
        start: *mut Soinfo,
    ) -> *mut ElfSym;
    pub fn find_containing_library(addr: *const c_void) -> *mut Soinfo;
    pub fn dladdr_find_symbol(si: *mut Soinfo, addr: *const c_void) -> *mut ElfSym;
    pub fn dlsym_handle_lookup(si: *mut Soinfo, name: *const c_char) -> *mut ElfSym;
    pub fn debuggerd_init();
    pub fn notify_gdb_of_libraries();
    pub fn linker_get_error_buffer() -> *mut c_char;
    pub fn linker_get_error_buffer_size() -> usize;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_math() {
        assert_eq!(PAGE_SIZE, 4096);
        assert_eq!(PAGE_MASK, !4095usize);
        assert_eq!(page_start(0x1234), 0x1000);
        assert_eq!(page_offset(0x1234), 0x234);
        assert_eq!(page_end(0x1000), 0x1000);
        assert_eq!(page_end(0x1001), 0x2000);
        assert_eq!(page_end(0x1FFF), 0x2000);
        // макрос в C на границе страницы: PAGE_END(PAGE_END(x)) стабилен
        assert_eq!(page_end(page_end(0x1234)), page_end(0x1234));
    }

    #[test]
    fn flags_and_len() {
        assert_eq!(FLAG_LINKED, 0x0000_0001);
        assert_eq!(FLAG_EXE, 0x0000_0004);
        assert_eq!(FLAG_LINKER, 0x0000_0010);
        assert_eq!(SOINFO_NAME_LEN, 128);
    }

    #[test]
    fn rdebug_state_values() {
        assert_eq!(RT_CONSISTENT, 0);
        assert_eq!(RT_ADD, 1);
        assert_eq!(RT_DELETE, 2);
        assert_eq!(RDebugState::default() as i32, RT_CONSISTENT);
        assert_eq!(RDebugState::from_i32(2), Some(RDebugState::Delete));
        assert_eq!(RDebugState::from_i32(99), None);
        let rd = RDebug::default();
        assert_eq!(rd.r_state, RT_CONSISTENT);
        assert!(rd.r_map.is_null());
        assert!(rd.r_brk.is_none());
    }

    #[test]
    fn elf_sizes() {
        assert_eq!(std::mem::size_of::<Elf64Phdr>(), 56);
        assert_eq!(std::mem::size_of::<Elf32Phdr>(), 32);
        assert_eq!(std::mem::size_of::<Elf64Dyn>(), 16);
        assert_eq!(std::mem::size_of::<Elf32Dyn>(), 8);
        assert_eq!(std::mem::size_of::<Elf64Sym>(), 24);
        assert_eq!(std::mem::size_of::<Elf32Sym>(), 16);
        assert_eq!(std::mem::size_of::<Elf64Rela>(), 24);
        assert_eq!(std::mem::size_of::<Elf32Rela>(), 12);
        assert_eq!(std::mem::size_of::<Elf64Rel>(), 16);
        assert_eq!(std::mem::size_of::<Elf32Rel>(), 8);
    }

    #[test]
    fn link_map_layout() {
        // 5 полей по размеру указателя: addr, name, ld, next, prev.
        assert_eq!(
            std::mem::size_of::<LinkMapT>(),
            5 * std::mem::size_of::<usize>()
        );
        assert_eq!(std::mem::offset_of!(LinkMapT, l_addr), 0);
        let lm = LinkMapT::default();
        assert!(!lm.has_next());
        assert!(!lm.has_prev());
        assert!(lm.l_name.is_null());
    }

    #[test]
    fn soinfo_zeroed_and_helpers() {
        let mut si = Soinfo::new();
        si.flags = FLAG_LINKED | FLAG_EXE;
        assert!(si.is_linked());
        assert!(si.is_exe());
        assert!(!si.is_linker());
        assert!(si.phdr.is_null());
        assert!(si.init_func.is_none());
        assert!(si.fini_func.is_none());
        assert!(!si.constructors_called);
        assert!(!si.has_DT_SYMBOLIC);
        assert_eq!(si.name_bytes().len(), 0);
        assert_eq!(si.name_lossy(), "");
        // адрес перевода load_bias — wrapping
        si.load_bias = 0x1000u64 as ElfAddr;
        assert_eq!(si.translate_addr(0x40), 0x1040u64 as ElfAddr);
        // имя до первого NUL
        si.name[0] = b'l' as c_char;
        si.name[1] = b'i' as c_char;
        si.name[2] = b'b' as c_char;
        assert_eq!(si.name_lossy(), "lib");
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn soinfo64_layout() {
        // LP64 + USE_RELA, без ARM/MIPS-полей (x86_64/aarch64 хост).
        assert!(USE_RELA);
        assert_eq!(std::mem::offset_of!(Soinfo, name), 0);
        assert_eq!(std::mem::offset_of!(Soinfo, phdr), 128);
        assert_eq!(std::mem::offset_of!(Soinfo, phnum), 136);
        assert_eq!(std::mem::offset_of!(Soinfo, dynamic), 168);
        assert_eq!(std::mem::offset_of!(Soinfo, next), 176);
        assert_eq!(std::mem::offset_of!(Soinfo, plt_rela), 240);
        assert_eq!(std::mem::offset_of!(Soinfo, init_array), 288);
        assert_eq!(std::mem::offset_of!(Soinfo, ref_count), 336);
        assert_eq!(std::mem::offset_of!(Soinfo, link_map), 344);
        assert_eq!(std::mem::offset_of!(Soinfo, load_bias), 392);
        assert_eq!(std::mem::size_of::<Soinfo>(), 408);
        let _ = ElfAddr::MAX;
    }

    #[cfg(not(target_pointer_width = "64"))]
    #[test]
    fn soinfo32_uses_rel() {
        assert!(!USE_RELA);
        let si = Soinfo::new();
        assert_eq!(si.unused1, 0);
        assert_eq!(si.unused2, 0);
        assert_eq!(si.unused3, 0);
        assert!(si.plt_got.is_null());
        assert!(si.plt_rel.is_null());
        assert!(!si.has_text_relocations);
    }

    /// REALIZATION (desktop): все `Call*` — graceful neutral no-op:
    /// не падают, function-указатели не вызывают, состояние не трогают.
    #[cfg(not(target_os = "android"))]
    #[test]
    fn call_methods_neutral_on_desktop() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static CALLS: AtomicUsize = AtomicUsize::new(0);
        unsafe extern "C" fn bump() {
            CALLS.fetch_add(1, Ordering::SeqCst);
        }
        let mut si = Soinfo::new();
        si.call_constructors();
        si.call_destructors();
        si.call_pre_init_constructors();
        let mut fns: [LinkerFunctionT; 1] = [bump];
        si.call_array(
            b"init_array\0".as_ptr() as *const c_char,
            fns.as_mut_ptr(),
            1,
            false,
        );
        si.call_function(b"init_func\0".as_ptr() as *const c_char, bump);
        assert_eq!(CALLS.load(Ordering::SeqCst), 0);
        assert!(!si.constructors_called);
    }
}
