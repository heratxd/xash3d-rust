//! Порт `xash3d/loader/resource.c` (487 строк, Wine/MPlayer loader):
//! интерфейс загрузки ресурсов Win32 (`FindResource*`, `LoadResource`,
//! `SizeofResource`, `AccessResource`, `LockResource`, `FreeResource`,
//! `LoadStringA/W`, `LoadMessageA`, `EnumResource*A`).
//!
//! Чистая логика (парсинг STRINGTABLE-блока RT_STRING, парсинг
//! MESSAGE_RESOURCE_DATA, конверсия A->W, truncations/min/max,
//! ветвления HIWORD/16-bit) реализована реально на безопасных срезах.
//! PE/FFI/OS-части (`PE_*` из pe_resource.c, `MODULE32_LookupHMODULE`,
//! `WideCharToMultiByte`, heap) вынесены за локальные трейты
//! [`PeResourceBackend`] / [`WideToMultiByteConverter`] — см. NEEDS в SUMMARY.md.
//!
//! DEDUP: типы WORD/DWORD/UINT/INT/LONG/WIN_BOOL/WCHAR, HANDLE-алиасы
//! (HMODULE/HINSTANCE/HRSRC/HGLOBAL/HFILE), callback-типы ENUMRES*PROC A,
//! MESSAGE_RESOURCE_* раскладки, RT_STRING/RT_MESSAGELIST, CP_ACP,
//! HFILE_ERROR — минимальные локальные копии, центральный dedup позже.

use std::sync::atomic::{AtomicU16, Ordering};

// ---------------------------------------------------------------------------
// DEDUP: базовые Win-типы (windef.h; HANDLE = UINT при !STRICT)
// ---------------------------------------------------------------------------

pub type Word = u16;
pub type Dword = u32;
pub type Uint = u32;
pub type Int = i32;
pub type Long = i32;
pub type Byte = u8;
pub type Wchar = u16;
pub type WinBool = i32;
/// `HANDLE` (non-STRICT: UINT).
pub type Handle = u32;
/// DEDUP: `HMODULE` = `HINSTANCE`.
pub type HModule = Handle;
pub type HInstance = Handle;
pub type Hrsrc = Handle;
pub type HGlobal = Handle;
pub type HFile = Handle;
/// `LPVOID` как токен: `RES_LockResource` просто кастует handle в указатель,
/// в безопасном порте это тот же числовой токен.
pub type Lpvoid = usize;

// DEDUP: константы из winbase/windef/winnt.h
pub const CP_ACP: Uint = 0;
pub const HFILE_ERROR: HFile = u32::MAX; // ((HFILE)-1)
pub const WIN_TRUE: WinBool = 1;
pub const WIN_FALSE: WinBool = 0;
/// `RT_STRING` / `RT_STRINGW` = MAKEINTRESOURCE(6).
pub const RT_STRING: Word = 6;
/// `RT_MESSAGELIST` / `RT_MESSAGELISTW` = MAKEINTRESOURCE(11).
pub const RT_MESSAGELIST: Word = 11;
/// `MESSAGE_RESOURCE_UNICODE`.
pub const MESSAGE_RESOURCE_UNICODE: Word = 0x0001;
/// `HRSRC_MAP_BLOCKSIZE` (resource.c:36).
pub const HRSRC_MAP_BLOCKSIZE: i32 = 16;

/// HIWORD(x) в C.
pub fn hiword(x: u32) -> u16 {
    (x >> 16) as u16
}

/// LOWORD(x) в C.
pub fn loword(x: u32) -> u16 {
    x as u16
}

/// 16-битный handle: HIWORD == 0 (в C это `!HIWORD(hRsrc)`, с printf-ворнингом).
pub fn is_16bit_handle(h: Handle) -> bool {
    hiword(h) == 0
}

// ---------------------------------------------------------------------------
// WINE_LanguageId = 0x409 (english), resource.c:34.
// В C — глобальная WORD; здесь AtomicU16 с теми же getter/setter семантиками.
// ---------------------------------------------------------------------------

pub const WINE_LANGUAGE_ID_DEFAULT: Word = 0x409;
pub static WINE_LANGUAGE_ID: AtomicU16 = AtomicU16::new(WINE_LANGUAGE_ID_DEFAULT);

pub fn wine_language_id() -> Word {
    WINE_LANGUAGE_ID.load(Ordering::Relaxed)
}

pub fn set_wine_language_id(lang: Word) {
    WINE_LANGUAGE_ID.store(lang, Ordering::Relaxed);
}

// ---------------------------------------------------------------------------
// HRSRC_MAP / HRSRC_ELEM (resource.c:38-49) — в самом файле не используются,
// портированы как есть (elem: Vec вместо ручного alloc по BLOCKSIZE).
// ---------------------------------------------------------------------------

pub struct HrsrcElem {
    pub h_rsrc: Handle,
    pub res_type: Word,
}

pub struct HrsrcMap {
    pub n_alloc: i32,
    pub n_used: i32,
    pub elem: Vec<HrsrcElem>,
}

impl HrsrcMap {
    pub fn new() -> Self {
        HrsrcMap {
            n_alloc: 0,
            n_used: 0,
            elem: Vec::new(),
        }
    }
}

impl Default for HrsrcMap {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Аргументы ресурса: в C это LPCSTR/LPCWSTR, где ordinal кодируется
// MAKEINTRESOURCE (HIWORD == 0), а строка — ненулевым указателем (HIWORD != 0).
// Безопасный аналог — enum ниже.
// ---------------------------------------------------------------------------

/// Сырой аргумент ресурса A/W-вариантов (type/name).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResArg<'a> {
    /// MAKEINTRESOURCEW(x): младшее слово, HIWORD == 0.
    Ordinal(u16),
    /// LPCSTR (без терминатора; C-string сделает backend-шпион на FFI-границе).
    Ansi(&'a [u8]),
    /// LPCWSTR (без терминатора).
    Wide(&'a [u16]),
}

impl<'a> ResArg<'a> {
    /// MAKEINTRESOURCEW/A: `(WORD)(i)`.
    pub const fn make_int_resource(i: u32) -> Self {
        ResArg::Ordinal(i as u16)
    }

    pub fn is_ordinal(&self) -> bool {
        matches!(self, ResArg::Ordinal(_))
    }
}

/// Нормализованный (wide) аргумент для PE_FindResourceExW.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WideResRef<'a> {
    Ordinal(u16),
    Str(&'a [u16]),
    Owned(Vec<u16>),
}

impl<'a> WideResRef<'a> {
    pub fn is_ordinal(&self) -> bool {
        matches!(self, WideResRef::Ordinal(_))
    }

    pub fn ordinal(&self) -> Option<u16> {
        match self {
            WideResRef::Ordinal(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_wide_str(&self) -> Option<&[u16]> {
        match self {
            WideResRef::Ordinal(_) => None,
            WideResRef::Str(s) => Some(s),
            WideResRef::Owned(v) => Some(v),
        }
    }
}

/// HEAP_strdupAtoW (ext.c:203): `answer[i] = (short)string[i]` —
/// знаковое расширение CHAR (i8) в WCHAR, т.е. 0xFF -> 0xFFFF.
pub fn ansi_to_wide(bytes: &[u8]) -> Vec<u16> {
    bytes.iter().map(|&b| b as i8 as u16).collect()
}

/// reinterpret ANSI-байтов как LE-WCHAR (нужно только для A-аргумента
/// в *W-вызове, где C просто кастует указатель; безопасного аналога нет —
/// см. NEEDS в SUMMARY.md).
fn ansi_reinterpret_le_wide(bytes: &[u8]) -> Vec<u16> {
    bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect()
}

/// C-условие `HIWORD(ptr) && !unicode`: строковый (не ordinal) аргумент
/// в ANSI-вызове нуждается в конверсии A->W.
pub fn needs_a_to_w_conversion(arg: &ResArg<'_>, unicode: bool) -> bool {
    !arg.is_ordinal() && !unicode
}

/// Конверсия аргумента к wide-форме (C: HEAP_strdupAtoW + HeapFree,
/// здесь Owned(Vec) живёт до конца вызова — heap заменён Vec).
pub fn to_wide_res_ref<'a>(arg: &ResArg<'a>, unicode: bool) -> WideResRef<'a> {
    match arg {
        ResArg::Ordinal(v) => WideResRef::Ordinal(*v),
        ResArg::Wide(s) => WideResRef::Str(s),
        ResArg::Ansi(bytes) => {
            if unicode {
                WideResRef::Owned(ansi_reinterpret_le_wide(bytes))
            } else {
                WideResRef::Owned(ansi_to_wide(bytes))
            }
        }
    }
}

// ---------------------------------------------------------------------------
// DEDUP: MESSAGE_RESOURCE_* раскладки (winnt.h:2021-2037, little-endian).
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MessageResourceEntry {
    pub length: u16,
    pub flags: u16,
}

impl MessageResourceEntry {
    pub const HEADER_SIZE: usize = 4;

    pub fn parse_at(data: &[u8], offset: usize) -> Option<Self> {
        Some(MessageResourceEntry {
            length: read_u16_le(data, offset)?,
            flags: read_u16_le(data, offset.checked_add(2)?)?,
        })
    }

    /// Текстовые байты записи: data[offset+4 .. offset+length] (с клампом к data).
    pub fn text<'a>(&self, data: &'a [u8], offset: usize) -> &'a [u8] {
        let start = offset.saturating_add(Self::HEADER_SIZE);
        if start >= data.len() {
            return &[];
        }
        let end = start
            .saturating_add((self.length as usize).saturating_sub(Self::HEADER_SIZE))
            .min(data.len());
        &data[start..end]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MessageResourceBlock {
    pub low_id: u32,
    pub high_id: u32,
    pub offset_to_entries: u32,
}

impl MessageResourceBlock {
    pub const SIZE: usize = 12;

    pub fn parse_at(data: &[u8], offset: usize) -> Option<Self> {
        Some(MessageResourceBlock {
            low_id: read_u32_le(data, offset)?,
            high_id: read_u32_le(data, offset.checked_add(4)?)?,
            offset_to_entries: read_u32_le(data, offset.checked_add(8)?)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageResourceData {
    pub number_of_blocks: u32,
    pub blocks: Vec<MessageResourceBlock>,
}

impl MessageResourceData {
    pub fn parse(data: &[u8]) -> Option<Self> {
        let n = read_u32_le(data, 0)?;
        let mut blocks = Vec::new();
        for i in 0..n as usize {
            let off = 4usize.checked_add(i.checked_mul(MessageResourceBlock::SIZE)?)?;
            blocks.push(MessageResourceBlock::parse_at(data, off)?);
        }
        Some(MessageResourceData {
            number_of_blocks: n,
            blocks,
        })
    }
}

pub fn read_u16_le(data: &[u8], offset: usize) -> Option<u16> {
    let b = data.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

pub fn read_u32_le(data: &[u8], offset: usize) -> Option<u32> {
    let b = data.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// DEDUP: callback-типы ENUMRES*A (winbase.h:808-812). FFI-указатели,
/// используются только как проброс в backend (PE_EnumResource*A).
pub type EnumResTypeProcA = Option<unsafe extern "C" fn(HModule, *mut i8, Long) -> WinBool>;
pub type EnumResNameProcA =
    Option<unsafe extern "C" fn(HModule, *const i8, *mut i8, Long) -> WinBool>;
pub type EnumResLangProcA =
    Option<unsafe extern "C" fn(HModule, *const i8, *const i8, Word, Long) -> WinBool>;

// ---------------------------------------------------------------------------
// Трейты-стабы FFI/OS (pe_resource.c, module.c, ext/kernel32).
// ---------------------------------------------------------------------------

/// Backend PE-ресурсов. Реальная реализация — pe_resource.c / DLL-загрузчик,
/// здесь — только контракт (методы по умолчанию возвращают нули, см.
/// [`NullPeBackend`]).
pub trait PeResourceBackend {
    /// `MODULE32_LookupHMODULE` -> `*WINE_MODREF` токен; None = NULL.
    fn lookup_hmodule(&self, _hmodule: HModule) -> Option<usize> {
        None
    }

    /// `PE_FindResourceExW(wm, name, type, lang)` — внимание: name ПЕРЕД type.
    fn find_resource_exw(
        &self,
        _wm: usize,
        _name: &WideResRef<'_>,
        _res_type: &WideResRef<'_>,
        _lang: Word,
    ) -> Hrsrc {
        0
    }

    /// `PE_SizeofResource(hModule, hRsrc)`.
    fn sizeof_resource(&self, _hmodule: HModule, _hrsrc: Hrsrc) -> Dword {
        0
    }

    /// `PE_LoadResource(wm, hRsrc)`; wm=None соответствует NULL-указателю,
    /// который C-код в RES_LoadResource может пробросить (см. res_load_resource).
    fn load_resource(&self, _wm: Option<usize>, _hrsrc: Hrsrc) -> HGlobal {
        0
    }

    /// `LockResource(h)` как байты ресурса (каст LPVOID -> данные).
    fn resource_data(&self, _hglobal: HGlobal) -> Option<&[u8]> {
        None
    }

    /// `LockResource(h)` как WCHAR-данные (для LoadStringW).
    fn resource_data_w(&self, _hglobal: HGlobal) -> Option<&[u16]> {
        None
    }

    /// `PE_EnumResourceTypesA`.
    fn enum_resource_types_a(
        &self,
        _hmodule: HModule,
        _lpfun: EnumResTypeProcA,
        _lparam: Long,
    ) -> WinBool {
        0
    }

    /// `PE_EnumResourceNamesA` (type — ANSI-аргумент как есть, без конверсии).
    fn enum_resource_names_a(
        &self,
        _hmodule: HModule,
        _res_type: &ResArg<'_>,
        _lpfun: EnumResNameProcA,
        _lparam: Long,
    ) -> WinBool {
        0
    }

    /// `PE_EnumResourceLanguagesA`.
    fn enum_resource_languages_a(
        &self,
        _hmodule: HModule,
        _res_type: &ResArg<'_>,
        _name: &ResArg<'_>,
        _lpfun: EnumResLangProcA,
        _lparam: Long,
    ) -> WinBool {
        0
    }
}

/// Пустой backend: всё null/0 (аналог «модуль не PE / ресурс не найден»).
pub struct NullPeBackend;

impl PeResourceBackend for NullPeBackend {}

/// `WideCharToMultiByte(codepage, flags, src, src_len, dst, dst_len, ...)`:
/// dst=None — запрос размера (C передаёт NULL, 0). Flags/контекст в C-вызове
/// нулевые, поэтому в трейтах не моделируются.
pub trait WideToMultiByteConverter {
    fn wide_char_to_multi_byte(
        &self,
        code_page: Uint,
        src: &[u16],
        dst: Option<&mut [u8]>,
    ) -> i32;
}

// ---------------------------------------------------------------------------
// Внутренние RES_* (в C — static; здесь pub для тестируемости).
// ---------------------------------------------------------------------------

/// RES_FindResource2 (resource.c:51-80). Порядок аргументов как в C:
/// (type, name), а в PE_FindResourceExW пробрасывается (name, type).
pub fn res_find_resource2<B: PeResourceBackend>(
    backend: &B,
    hmodule: HModule,
    res_type: &ResArg<'_>,
    name: &ResArg<'_>,
    lang: Word,
    unicode: bool,
) -> Hrsrc {
    let Some(wm) = backend.lookup_hmodule(hmodule) else {
        return 0;
    };
    let type_w = to_wide_res_ref(res_type, unicode);
    let name_w = to_wide_res_ref(name, unicode);
    backend.find_resource_exw(wm, &name_w, &type_w, lang)
}

/// RES_FindResource (resource.c:86-102). __TRY/__EXCEPT(page_fault)
/// в оригинале закомментированы — обработчика нет и здесь.
pub fn res_find_resource<B: PeResourceBackend>(
    backend: &B,
    hmodule: HModule,
    res_type: &ResArg<'_>,
    name: &ResArg<'_>,
    lang: Word,
    unicode: bool,
) -> Hrsrc {
    res_find_resource2(backend, hmodule, res_type, name, lang, unicode)
}

/// RES_SizeofResource (resource.c:107-130). printf про 16-бит выпал (библиотека).
pub fn res_sizeof_resource<B: PeResourceBackend>(
    backend: &B,
    hmodule: HModule,
    hrsrc: Hrsrc,
) -> Dword {
    if hmodule == 0 || hrsrc == 0 {
        return 0;
    }
    if is_16bit_handle(hrsrc) {
        return 0;
    }
    backend.sizeof_resource(hmodule, hrsrc)
}

/// RES_AccessResource (resource.c:135-148): FIXME «32-bit modules not yet
/// supported» — всегда HFILE_ERROR, ветвления сохранены как в C.
pub fn res_access_resource(hmodule: HModule, hrsrc: Hrsrc) -> HFile {
    if hmodule == 0 || hrsrc == 0 {
        return HFILE_ERROR;
    }
    HFILE_ERROR
}

/// RES_LoadResource (resource.c:153-174). Как в C: lookup происходит ДО
/// проверки `!hModule || !hRsrc`, а wm может оказаться None на входе
/// в PE_LoadResource (реальный backend сам вернёт 0 на !wm).
pub fn res_load_resource<B: PeResourceBackend>(
    backend: &B,
    hmodule: HModule,
    hrsrc: Hrsrc,
) -> HGlobal {
    let wm = backend.lookup_hmodule(hmodule);
    if hmodule == 0 || hrsrc == 0 {
        return 0;
    }
    if is_16bit_handle(hrsrc) {
        return 0;
    }
    backend.load_resource(wm, hrsrc)
}

/// RES_LockResource (resource.c:179-188): `(LPVOID)handle`.
pub fn res_lock_resource(handle: HGlobal) -> Lpvoid {
    handle as usize
}

/// RES_FreeResource (resource.c:193-197): `(WIN_BOOL)handle`.
pub fn res_free_resource(handle: HGlobal) -> WinBool {
    handle as i32
}

// ---------------------------------------------------------------------------
// Публичные FindResource*/LoadResource/SizeofResource/... (KERNEL32.*)
// ---------------------------------------------------------------------------

/// FindResourceA (KERNEL32.128): lang = WINE_LanguageId, unicode=false.
/// Аргументы как в C: (name, type).
pub fn find_resource_a<B: PeResourceBackend>(
    backend: &B,
    hmodule: HModule,
    name: &ResArg<'_>,
    res_type: &ResArg<'_>,
) -> Hrsrc {
    res_find_resource(backend, hmodule, res_type, name, wine_language_id(), false)
}

/// FindResourceW (KERNEL32.128 W): unicode=true.
pub fn find_resource_w<B: PeResourceBackend>(
    backend: &B,
    hmodule: HModule,
    name: &ResArg<'_>,
    res_type: &ResArg<'_>,
) -> Hrsrc {
    res_find_resource(backend, hmodule, res_type, name, wine_language_id(), true)
}

/// FindResourceExA (KERNEL32.129): аргументы (type, name, lang) — как в C.
pub fn find_resource_ex_a<B: PeResourceBackend>(
    backend: &B,
    hmodule: HModule,
    res_type: &ResArg<'_>,
    name: &ResArg<'_>,
    lang: Word,
) -> Hrsrc {
    res_find_resource(backend, hmodule, res_type, name, lang, false)
}

/// FindResourceExW: аргументы (type, name, lang), unicode=true.
pub fn find_resource_ex_w<B: PeResourceBackend>(
    backend: &B,
    hmodule: HModule,
    res_type: &ResArg<'_>,
    name: &ResArg<'_>,
    lang: Word,
) -> Hrsrc {
    res_find_resource(backend, hmodule, res_type, name, lang, true)
}

/// LoadResource (KERNEL32.370).
pub fn load_resource<B: PeResourceBackend>(
    backend: &B,
    hmodule: HInstance,
    hrsrc: Hrsrc,
) -> HGlobal {
    res_load_resource(backend, hmodule, hrsrc)
}

/// SizeofResource (KERNEL32.522).
pub fn size_of_resource<B: PeResourceBackend>(
    backend: &B,
    hmodule: HInstance,
    hrsrc: Hrsrc,
) -> Dword {
    res_sizeof_resource(backend, hmodule, hrsrc)
}

/// AccessResource (KERNEL32.64): возвращает INT (HFILE_ERROR как -1).
pub fn access_resource(hmodule: HModule, hrsrc: Hrsrc) -> Int {
    res_access_resource(hmodule, hrsrc) as i32
}

/// LockResource (KERNEL32.384).
pub fn lock_resource(handle: HGlobal) -> Lpvoid {
    res_lock_resource(handle)
}

/// FreeResource (KERNEL32.145).
pub fn free_resource(handle: HGlobal) -> WinBool {
    res_free_resource(handle)
}

/// EnumResourceTypesA (KERNEL32.90) -> PE_EnumResourceTypesA.
pub fn enum_resource_types_a<B: PeResourceBackend>(
    backend: &B,
    hmodule: HModule,
    lpfun: EnumResTypeProcA,
    lparam: Long,
) -> WinBool {
    backend.enum_resource_types_a(hmodule, lpfun, lparam)
}

/// EnumResourceNamesA (KERNEL32.88) -> PE_EnumResourceNamesA.
pub fn enum_resource_names_a<B: PeResourceBackend>(
    backend: &B,
    hmodule: HModule,
    res_type: &ResArg<'_>,
    lpfun: EnumResNameProcA,
    lparam: Long,
) -> WinBool {
    backend.enum_resource_names_a(hmodule, res_type, lpfun, lparam)
}

/// EnumResourceLanguagesA (KERNEL32.86) -> PE_EnumResourceLanguagesA.
pub fn enum_resource_languages_a<B: PeResourceBackend>(
    backend: &B,
    hmodule: HModule,
    res_type: &ResArg<'_>,
    name: &ResArg<'_>,
    lpfun: EnumResLangProcA,
    lparam: Long,
) -> WinBool {
    backend.enum_resource_languages_a(hmodule, res_type, name, lpfun, lparam)
}

// ---------------------------------------------------------------------------
// LoadStringW: чистая работа с STRINGTABLE-блоком RT_STRING.
// Блок: 16 строк подряд, каждая [WORD len][len WCHAR] (без терминатора).
// ---------------------------------------------------------------------------

/// Нормализация id из LoadStringW (resource.c:331-332):
/// `HIWORD(id)==0xFFFF` (netscape 3) -> `(UINT)(-((INT)id))`.
pub fn normalize_special_resource_id(resource_id: u32) -> u32 {
    if hiword(resource_id) == 0xFFFF {
        0u32.wrapping_sub(resource_id)
    } else {
        resource_id
    }
}

/// Ordinal RT_STRING-ресурса для id: `((id>>4)&0xffff)+1` (resource.c:338).
/// Значение 0x10000 усекается в WORD как в C (каст к LPCWSTR).
pub fn string_resource_ordinal(resource_id: u32) -> u16 {
    let id = normalize_special_resource_id(resource_id);
    (((id >> 4) & 0xFFFF) + 1) as u16
}

/// Достать запись `id & 0xf` из STRINGTABLE-блока (resource.c:345-347).
/// В C ходьба без проверки границ; здесь выход за блок -> None.
pub fn string_entry_from_block(block: &[u16], resource_id: u32) -> Option<&[u16]> {
    let id = normalize_special_resource_id(resource_id);
    let string_num = (id & 0x000F) as usize;
    let mut pos = 0usize;
    for _ in 0..string_num {
        let len = *block.get(pos)? as usize;
        pos = pos.checked_add(len)?.checked_add(1)?;
    }
    let len = *block.get(pos)? as usize;
    let start = pos.checked_add(1)?;
    let end = start.checked_add(len)?;
    block.get(start..end)
}

/// Копирование записи в буфер (resource.c:351-367):
/// buffer=None -> вернуть *p (длину); i = min(buflen-1, *p);
/// i>0 -> memcpy + buffer[i]=0; иначе при buflen>1 -> buffer[0]=0, вернуть 0;
/// иначе вернуть i (при buflen<=0 это -1/уменьшение — как в C).
/// Записи за пределы `buffer` не пишутся (в C полагаются на buflen).
pub fn copy_string_w_entry(entry: &[u16], mut buffer: Option<&mut [u16]>, buflen: i32) -> i32 {
    let Some(buf) = buffer.as_deref_mut() else {
        return entry.len() as i32;
    };
    let i = (buflen - 1).min(entry.len() as i32);
    if i > 0 {
        let n = (i as usize).min(entry.len()).min(buf.len());
        buf[..n].copy_from_slice(&entry[..n]);
        if (i as usize) < buf.len() {
            buf[i as usize] = 0;
        }
    } else if buflen > 1 {
        if !buf.is_empty() {
            buf[0] = 0;
        }
        return 0;
    }
    i
}

/// LoadStringW (USER32.376).
pub fn load_string_w<B: PeResourceBackend>(
    backend: &B,
    instance: HInstance,
    resource_id: u32,
    buffer: Option<&mut [u16]>,
    buflen: i32,
) -> i32 {
    let ordinal = string_resource_ordinal(resource_id);
    let hrsrc = find_resource_w(
        backend,
        instance,
        &ResArg::Ordinal(ordinal),
        &ResArg::Ordinal(RT_STRING),
    );
    if hrsrc == 0 {
        return 0;
    }
    let hmem = load_resource(backend, instance, hrsrc);
    if hmem == 0 {
        return 0;
    }
    let Some(data) = backend.resource_data_w(hmem) else {
        return 0;
    };
    let Some(entry) = string_entry_from_block(data, resource_id) else {
        return 0;
    };
    copy_string_w_entry(entry, buffer, buflen)
}

// ---------------------------------------------------------------------------
// LoadStringA (USER32.375): HeapAlloc заменён на Vec, WideCharToMultiByte —
// за трейтом конвертера. Логика/retval-ветки как в C (resource.c:272-317).
// ---------------------------------------------------------------------------

pub fn load_string_a<B: PeResourceBackend, C: WideToMultiByteConverter>(
    backend: &B,
    converter: &C,
    instance: HInstance,
    resource_id: u32,
    mut buffer: Option<&mut [u8]>,
    buflen: i32,
) -> i32 {
    if let Some(buf) = buffer.as_mut() {
        if buflen > 0 && !buf.is_empty() {
            buf[0] = 0;
        }
    }

    let mut wbuflen = load_string_w(backend, instance, resource_id, None, 0);
    if wbuflen == 0 {
        return 0;
    }
    wbuflen += 1;
    if wbuflen < 0 {
        return 0;
    }

    let mut retval: i32 = 0;
    let mut wbuf = vec![0u16; wbuflen as usize];
    let n = load_string_w(backend, instance, resource_id, Some(&mut wbuf[..]), wbuflen);
    if n > 0 {
        let src = &wbuf[..(n as usize).min(wbuf.len())];
        let mut abuflen = converter.wide_char_to_multi_byte(CP_ACP, src, None);
        if abuflen > 0 {
            if buffer.is_none() || buflen == 0 {
                retval = abuflen;
            } else {
                let mut abuf = vec![0u8; abuflen as usize];
                abuflen = converter.wide_char_to_multi_byte(CP_ACP, src, Some(&mut abuf[..]));
                if abuflen > 0 {
                    abuflen = abuflen.min(buflen - 1);
                    if let Some(buf) = buffer.as_mut() {
                        let m = (abuflen as usize).min(buf.len()).min(abuf.len());
                        buf[..m].copy_from_slice(&abuf[..m]);
                        if (abuflen as usize) < buf.len() {
                            buf[abuflen as usize] = 0;
                        }
                        retval = abuflen;
                    }
                }
            }
        }
    }
    retval
}

// ---------------------------------------------------------------------------
// LoadMessageA (internal, resource.c:395-448): поиск по
// MESSAGE_RESOURCE_DATA байт-в-байт, с проверками границ вместо UB.
// ---------------------------------------------------------------------------

/// Найденная запись сообщения: смещение в data + индекс внутри блока.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MessageEntryView {
    pub offset: usize,
    pub length: u16,
    pub flags: u16,
    pub index_in_block: u32,
}

/// Первые две фазы LoadMessageA: найти блок по [LowId,HighId], затем
/// пропустить `id-LowId` записей (Length==0 на пропуске -> None, как `return 0` в C).
pub fn find_message_entry(data: &[u8], id: u32) -> Option<MessageEntryView> {
    let number_of_blocks = read_u32_le(data, 0)?;
    let mut block_off = 4usize;
    let mut found: Option<(usize, u32)> = None;
    for _ in 0..number_of_blocks {
        let block = MessageResourceBlock::parse_at(data, block_off)?;
        if id >= block.low_id && id <= block.high_id {
            found = Some((block.offset_to_entries as usize, id - block.low_id));
            break;
        }
        block_off = block_off.checked_add(MessageResourceBlock::SIZE)?;
    }
    let (mut entry_off, index) = found?;
    for _ in 0..index {
        let len = read_u16_le(data, entry_off)? as usize;
        if len == 0 {
            return None;
        }
        entry_off = entry_off.checked_add(len)?;
        if entry_off > data.len() {
            return None;
        }
    }
    let entry = MessageResourceEntry::parse_at(data, entry_off)?;
    Some(MessageEntryView {
        offset: entry_off,
        length: entry.length,
        flags: entry.flags,
        index_in_block: index,
    })
}

/// Чистая часть LoadMessageA на готовых байтах ресурса (resource.c:431-447):
/// slen = Length (длина ВКЛЮЧАЯ заголовок — как в C);
/// i = min(buflen-1, slen); buffer=None -> вернуть slen;
/// i>0 -> lstrcpynA(buffer, Text, i) + buffer[i]=0 (lstrcpyn копирует
/// максимум i-1 символов — сохранено); иначе при buflen>1 -> buffer[0]=0, вернуть 0;
/// вернуть i. Flags (в т.ч. MESSAGE_RESOURCE_UNICODE) как в C игнорируются.
pub fn load_message_a_from_data(
    data: &[u8],
    id: u32,
    mut buffer: Option<&mut [u8]>,
    buflen: i32,
) -> i32 {
    let Some(view) = find_message_entry(data, id) else {
        return 0;
    };
    let entry = MessageResourceEntry {
        length: view.length,
        flags: view.flags,
    };
    let slen = view.length as i32;
    let i = (buflen - 1).min(slen);
    let Some(buf) = buffer.as_mut() else {
        return slen;
    };
    if i > 0 {
        let text = entry.text(data, view.offset);
        // lstrcpynA(dst, src, i): не более i-1 символов + NUL.
        let max_copy = (i - 1) as usize;
        let src_len = text.iter().position(|&c| c == 0).unwrap_or(text.len());
        let n = max_copy.min(src_len).min(buf.len());
        buf[..n].copy_from_slice(&text[..n]);
        if n < buf.len() {
            buf[n] = 0;
        }
        if (i as usize) < buf.len() {
            buf[i as usize] = 0;
        }
    } else if buflen > 1 {
        if !buf.is_empty() {
            buf[0] = 0;
        }
        return 0;
    }
    i
}

/// LoadMessageA (internal) целиком: ресурс RT_MESSAGELIST(11), имя = 1.
pub fn load_message_a<B: PeResourceBackend>(
    backend: &B,
    instance: HModule,
    id: u32,
    lang: Word,
    buffer: Option<&mut [u8]>,
    buflen: i32,
) -> i32 {
    let hrsrc = find_resource_ex_w(
        backend,
        instance,
        &ResArg::Ordinal(RT_MESSAGELIST),
        &ResArg::Ordinal(1),
        lang,
    );
    if hrsrc == 0 {
        return 0;
    }
    let hmem = load_resource(backend, instance, hrsrc);
    if hmem == 0 {
        return 0;
    }
    let Some(data) = backend.resource_data(hmem) else {
        return 0;
    };
    load_message_a_from_data(data, id, buffer, buflen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[derive(Debug, Clone, PartialEq)]
    enum TestWide {
        Ordinal(u16),
        Str(Vec<u16>),
    }

    fn describe(w: &WideResRef<'_>) -> TestWide {
        match w {
            WideResRef::Ordinal(v) => TestWide::Ordinal(*v),
            WideResRef::Str(s) => TestWide::Str(s.to_vec()),
            WideResRef::Owned(v) => TestWide::Str(v.clone()),
        }
    }

    struct MockBackend {
        wm: Option<usize>,
        find_result: Hrsrc,
        size_result: Dword,
        load_result: HGlobal,
        data_w: Vec<u16>,
        data: Vec<u8>,
        enum_result: WinBool,
        find_calls: Cell<u32>,
        last_name: RefCell<Option<TestWide>>,
        last_type: RefCell<Option<TestWide>>,
        last_lang: Cell<Word>,
    }

    impl MockBackend {
        fn new() -> Self {
            MockBackend {
                wm: Some(0xABC),
                find_result: 0x0001_0000,
                size_result: 42,
                load_result: 0x2000,
                data_w: Vec::new(),
                data: Vec::new(),
                enum_result: 1,
                find_calls: Cell::new(0),
                last_name: RefCell::new(None),
                last_type: RefCell::new(None),
                last_lang: Cell::new(0),
            }
        }
    }

    impl PeResourceBackend for MockBackend {
        fn lookup_hmodule(&self, _hmodule: HModule) -> Option<usize> {
            self.wm
        }
        fn find_resource_exw(
            &self,
            _wm: usize,
            name: &WideResRef<'_>,
            res_type: &WideResRef<'_>,
            lang: Word,
        ) -> Hrsrc {
            self.find_calls.set(self.find_calls.get() + 1);
            *self.last_name.borrow_mut() = Some(describe(name));
            *self.last_type.borrow_mut() = Some(describe(res_type));
            self.last_lang.set(lang);
            self.find_result
        }
        fn sizeof_resource(&self, _hmodule: HModule, _hrsrc: Hrsrc) -> Dword {
            self.size_result
        }
        fn load_resource(&self, _wm: Option<usize>, _hrsrc: Hrsrc) -> HGlobal {
            self.load_result
        }
        fn resource_data(&self, _hglobal: HGlobal) -> Option<&[u8]> {
            if self.load_result == 0 {
                None
            } else {
                Some(&self.data)
            }
        }
        fn resource_data_w(&self, _hglobal: HGlobal) -> Option<&[u16]> {
            if self.load_result == 0 {
                None
            } else {
                Some(&self.data_w)
            }
        }
        fn enum_resource_types_a(
            &self,
            _hmodule: HModule,
            _lpfun: EnumResTypeProcA,
            _lparam: Long,
        ) -> WinBool {
            self.enum_result
        }
        fn enum_resource_names_a(
            &self,
            _hmodule: HModule,
            _res_type: &ResArg<'_>,
            _lpfun: EnumResNameProcA,
            _lparam: Long,
        ) -> WinBool {
            self.enum_result
        }
        fn enum_resource_languages_a(
            &self,
            _hmodule: HModule,
            _res_type: &ResArg<'_>,
            _name: &ResArg<'_>,
            _lpfun: EnumResLangProcA,
            _lparam: Long,
        ) -> WinBool {
            self.enum_result
        }
    }

    struct MockConverter;

    impl WideToMultiByteConverter for MockConverter {
        fn wide_char_to_multi_byte(
            &self,
            _code_page: Uint,
            src: &[u16],
            dst: Option<&mut [u8]>,
        ) -> i32 {
            match dst {
                None => src.len() as i32,
                Some(out) => {
                    let n = src.len().min(out.len());
                    for i in 0..n {
                        out[i] = if src[i] < 128 { src[i] as u8 } else { b'?' };
                    }
                    n as i32
                }
            }
        }
    }

    fn string_block() -> Vec<u16> {
        // ["hi", "bye"]
        vec![2, 'h' as u16, 'i' as u16, 3, 'b' as u16, 'y' as u16, 'e' as u16]
    }

    fn message_data() -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&1u32.to_le_bytes()); // NumberOfBlocks
        v.extend_from_slice(&100u32.to_le_bytes()); // LowId
        v.extend_from_slice(&102u32.to_le_bytes()); // HighId
        v.extend_from_slice(&16u32.to_le_bytes()); // OffsetToEntries
        for text in [&b"abc"[..], &b"de"[..], &b""[..]] {
            v.extend_from_slice(&((4 + text.len()) as u16).to_le_bytes());
            v.extend_from_slice(&0u16.to_le_bytes()); // flags
            v.extend_from_slice(text);
        }
        v
    }

    #[test]
    fn hiword_loword_and_16bit() {
        assert_eq!(hiword(0x1234_5678), 0x1234);
        assert_eq!(loword(0x1234_5678), 0x5678);
        assert!(is_16bit_handle(0x0000_1234));
        assert!(!is_16bit_handle(0x0001_0000));
    }

    #[test]
    fn ansi_to_wide_sign_extends() {
        assert_eq!(ansi_to_wide(b"AB"), vec![0x41u16, 0x42]);
        assert_eq!(ansi_to_wide(&[0xFF, 0x80]), vec![0xFFFFu16, 0xFF80]);
    }

    #[test]
    fn needs_conversion_rule() {
        assert!(needs_a_to_w_conversion(&ResArg::Ansi(b"x"), false));
        assert!(!needs_a_to_w_conversion(&ResArg::Ansi(b"x"), true));
        assert!(!needs_a_to_w_conversion(&ResArg::Ordinal(5), false));
        assert!(matches!(
            ResArg::make_int_resource(0x1_0006),
            ResArg::Ordinal(6)
        ));
    }

    #[test]
    fn find_resource_a_converts_and_swaps_name_type() {
        let b = MockBackend::new();
        let r = find_resource_a(&b, 0x1000, &ResArg::Ansi(b"NAME"), &ResArg::Ansi(b"TYP"));
        assert_eq!(r, 0x0001_0000);
        assert_eq!(
            *b.last_name.borrow(),
            Some(TestWide::Str(vec![0x4E, 0x41, 0x4D, 0x45]))
        );
        assert_eq!(
            *b.last_type.borrow(),
            Some(TestWide::Str(vec![0x54, 0x59, 0x50]))
        );
        assert_eq!(b.last_lang.get(), 0x409);
    }

    #[test]
    fn find_resource_ex_w_keeps_ordinal_and_wide() {
        let b = MockBackend::new();
        let wide_name = [0x41u16, 0x42];
        let r = find_resource_ex_w(
            &b,
            0x1000,
            &ResArg::Ordinal(6),
            &ResArg::Wide(&wide_name),
            0x407,
        );
        assert_eq!(r, 0x0001_0000);
        assert_eq!(*b.last_name.borrow(), Some(TestWide::Str(vec![0x41, 0x42])));
        assert_eq!(*b.last_type.borrow(), Some(TestWide::Ordinal(6)));
        assert_eq!(b.last_lang.get(), 0x407);
    }

    #[test]
    fn find_resource_no_module_returns_zero_without_call() {
        let mut b = MockBackend::new();
        b.wm = None;
        assert_eq!(find_resource_a(&b, 0x1000, &ResArg::Ansi(b"N"), &ResArg::Ansi(b"T")), 0);
        assert_eq!(b.find_calls.get(), 0);
    }

    #[test]
    fn language_id_global_get_set() {
        set_wine_language_id(0x407);
        assert_eq!(wine_language_id(), 0x407);
        set_wine_language_id(WINE_LANGUAGE_ID_DEFAULT);
    }

    #[test]
    fn sizeof_and_load_guards() {
        let b = MockBackend::new();
        assert_eq!(size_of_resource(&b, 0, 0x0001_0000), 0);
        assert_eq!(size_of_resource(&b, 1, 0), 0);
        assert_eq!(size_of_resource(&b, 1, 0x0000_1234), 0); // 16-bit
        assert_eq!(size_of_resource(&b, 1, 0x0001_0000), 42);

        assert_eq!(load_resource(&b, 0, 0x0001_0000), 0);
        assert_eq!(load_resource(&b, 1, 0), 0);
        assert_eq!(load_resource(&b, 1, 0x0000_1234), 0); // 16-bit
        assert_eq!(load_resource(&b, 1, 0x0001_0000), 0x2000);
    }

    #[test]
    fn access_is_always_hfile_error() {
        assert_eq!(access_resource(1, 0x0001_0000), -1);
        assert_eq!(access_resource(0, 0), -1);
        assert_eq!(res_access_resource(1, 0x0001_0000), HFILE_ERROR);
    }

    #[test]
    fn lock_and_free_are_casts() {
        assert_eq!(lock_resource(0x1234), 0x1234usize);
        assert_eq!(free_resource(0), 0);
        assert_eq!(free_resource(5), 5);
    }

    #[test]
    fn enum_passthrough() {
        let b = MockBackend::new();
        assert_eq!(enum_resource_types_a(&b, 1, None, 77), 1);
        assert_eq!(enum_resource_names_a(&b, 1, &ResArg::Ordinal(6), None, 0), 1);
        assert_eq!(
            enum_resource_languages_a(&b, 1, &ResArg::Ordinal(6), &ResArg::Ordinal(1), None, 0),
            1
        );
    }

    #[test]
    fn normalize_and_ordinal() {
        assert_eq!(normalize_special_resource_id(0xFFFF_FFF0), 0x10);
        assert_eq!(normalize_special_resource_id(0x11), 0x11);
        assert_eq!(string_resource_ordinal(0x10), 2);
        assert_eq!(string_resource_ordinal(0x11), 2);
        assert_eq!(string_resource_ordinal(0xFFFF_FFF0), 2);
    }

    #[test]
    fn string_entry_walk() {
        let block = string_block();
        assert_eq!(string_entry_from_block(&block, 0x10), Some(&[0x68u16, 0x69][..]));
        assert_eq!(
            string_entry_from_block(&block, 0x11),
            Some(&[0x62u16, 0x79, 0x65][..])
        );
        assert_eq!(string_entry_from_block(&block, 0x12), None); // OOB
        assert_eq!(string_entry_from_block(&[], 0x10), None);
    }

    #[test]
    fn load_string_w_copy_semantics() {
        let b = MockBackend {
            data_w: string_block(),
            ..MockBackend::new()
        };
        // buffer=None -> длина записи
        assert_eq!(load_string_w(&b, 1, 0x10, None, 0), 2);
        assert_eq!(load_string_w(&b, 1, 0x11, None, 0), 3);
        // полное копирование
        let mut buf = [0xFFFFu16; 8];
        assert_eq!(load_string_w(&b, 1, 0x11, Some(&mut buf[..]), 8), 3);
        assert_eq!(&buf[..4], &[0x62, 0x79, 0x65, 0][..]);
        // buflen=2 -> i=min(1,3)=1
        let mut buf = [0xFFFFu16; 8];
        assert_eq!(load_string_w(&b, 1, 0x11, Some(&mut buf[..]), 2), 1);
        assert_eq!(buf[0], 0x62);
        assert_eq!(buf[1], 0);
        // buflen=1 -> i=0, буфер не трогается (C пишет только при buflen>1)
        let mut buf = [0xFFFFu16; 8];
        assert_eq!(load_string_w(&b, 1, 0x11, Some(&mut buf[..]), 1), 0);
        assert_eq!(buf[0], 0xFFFF);
        // buflen=0 с буфером -> i=-1 как в C
        let mut buf = [0xFFFFu16; 8];
        assert_eq!(load_string_w(&b, 1, 0x11, Some(&mut buf[..]), 0), -1);
    }

    #[test]
    fn load_string_w_empty_and_missing() {
        let b = MockBackend {
            data_w: vec![0, 2, 'h' as u16, 'i' as u16],
            ..MockBackend::new()
        };
        let mut buf = [0xFFFFu16; 4];
        assert_eq!(load_string_w(&b, 1, 0x10, Some(&mut buf[..]), 4), 0);
        assert_eq!(buf[0], 0);

        let missing = MockBackend {
            find_result: 0,
            ..MockBackend::new()
        };
        assert_eq!(load_string_w(&missing, 1, 0x10, None, 0), 0);
    }

    #[test]
    fn load_string_a_full_and_query() {
        let b = MockBackend {
            data_w: string_block(),
            ..MockBackend::new()
        };
        let conv = MockConverter;
        let mut buf = [0xFFu8; 16];
        assert_eq!(load_string_a(&b, &conv, 1, 0x11, Some(&mut buf[..]), 16), 3);
        assert_eq!(&buf[..4], b"bye\0");
        // buffer=None -> abuflen из converter-запроса
        assert_eq!(load_string_a(&b, &conv, 1, 0x11, None, 0), 3);
        // buflen=1 -> min(3, 0)=0
        let mut buf = [0xFFu8; 16];
        assert_eq!(load_string_a(&b, &conv, 1, 0x11, Some(&mut buf[..]), 1), 0);
        assert_eq!(buf[0], 0);
        // нет ресурса -> 0 и буфер обнулён первым символом
        let missing = MockBackend {
            find_result: 0,
            ..MockBackend::new()
        };
        let mut buf = [0xFFu8; 4];
        assert_eq!(load_string_a(&missing, &conv, 1, 0x11, Some(&mut buf[..]), 4), 0);
        assert_eq!(buf[0], 0);
    }

    #[test]
    fn message_parse_and_find() {
        let data = message_data();
        let parsed = MessageResourceData::parse(&data).unwrap();
        assert_eq!(parsed.number_of_blocks, 1);
        assert_eq!(parsed.blocks[0].low_id, 100);
        assert_eq!(parsed.blocks[0].high_id, 102);

        let v0 = find_message_entry(&data, 100).unwrap();
        assert_eq!(v0.offset, 16);
        assert_eq!(v0.length, 7);
        let v1 = find_message_entry(&data, 101).unwrap();
        assert_eq!(v1.index_in_block, 1);
        assert_eq!(v1.length, 6);
        assert!(find_message_entry(&data, 99).is_none());
        assert!(find_message_entry(&data, 103).is_none());
        assert!(find_message_entry(&[], 100).is_none());
    }

    #[test]
    fn load_message_a_from_data_semantics() {
        let data = message_data();
        // buffer=None -> slen = Length целиком (7 для "abc")
        assert_eq!(load_message_a_from_data(&data, 100, None, 0), 7);
        // полная строка "de": return slen=6, в буфере "de\0"
        let mut buf = [0xFFu8; 16];
        assert_eq!(load_message_a_from_data(&data, 101, Some(&mut buf[..]), 16), 6);
        assert_eq!(&buf[..3], b"de\0");
        assert_eq!(buf[6], 0);
        // buflen=3: i=min(2,7)=2, lstrcpyn копирует максимум i-1=1 символ
        let mut buf = [0xFFu8; 16];
        assert_eq!(load_message_a_from_data(&data, 100, Some(&mut buf[..]), 3), 2);
        assert_eq!(buf[0], b'a');
        assert_eq!(buf[1], 0);
        assert_eq!(buf[2], 0);
        // пустая запись (id=102, Length=4, текста нет): slen=4, i=4,
        // lstrcpyn кладёт только NUL в buffer[0], return i=4 — как в C
        let mut buf = [0xFFu8; 16];
        assert_eq!(load_message_a_from_data(&data, 102, Some(&mut buf[..]), 16), 4);
        assert_eq!(buf[0], 0);
        // вне диапазона
        let mut buf = [0xFFu8; 16];
        assert_eq!(load_message_a_from_data(&data, 999, Some(&mut buf[..]), 16), 0);
    }

    #[test]
    fn load_message_a_zero_length_on_walk() {
        let mut data = message_data();
        // запись 1 ("de") в offset 23: зануляем её Length
        data[23] = 0;
        data[24] = 0;
        let mut buf = [0xFFu8; 16];
        assert_eq!(load_message_a_from_data(&data, 102, Some(&mut buf[..]), 16), 0);
        // а первая запись по-прежнему читается
        assert_eq!(load_message_a_from_data(&data, 100, None, 0), 7);
    }

    #[test]
    fn load_message_a_backend_roundtrip() {
        let b = MockBackend {
            data: message_data(),
            ..MockBackend::new()
        };
        let mut buf = [0xFFu8; 16];
        assert_eq!(load_message_a(&b, 1, 101, 0x409, Some(&mut buf[..]), 16), 6);
        assert_eq!(&buf[..3], b"de\0");
        // проброс: type=11 (RT_MESSAGELIST), name=1
        assert_eq!(*b.last_type.borrow(), Some(TestWide::Ordinal(11)));
        assert_eq!(*b.last_name.borrow(), Some(TestWide::Ordinal(1)));
        assert_eq!(b.last_lang.get(), 0x409);
    }

    #[test]
    fn null_backend_all_zero() {
        let b = NullPeBackend;
        assert_eq!(find_resource_a(&b, 1, &ResArg::Ordinal(1), &ResArg::Ordinal(2)), 0);
        assert_eq!(size_of_resource(&b, 1, 0x0001_0000), 0);
        assert_eq!(load_resource(&b, 1, 0x0001_0000), 0);
        assert_eq!(load_string_w(&b, 1, 0x10, None, 0), 0);
        assert_eq!(load_message_a(&b, 1, 5, 0x409, None, 0), 0);
    }

    #[test]
    fn hrsrc_map_empty() {
        let m = HrsrcMap::new();
        assert_eq!(m.n_alloc, 0);
        assert_eq!(m.n_used, 0);
        assert!(m.elem.is_empty());
        assert_eq!(HRSRC_MAP_BLOCKSIZE, 16);
    }
}
