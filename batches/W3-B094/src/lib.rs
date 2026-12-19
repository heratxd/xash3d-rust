//! Порт `xash3d/loader/pe_resource.c` (396 строк): PE resource directory —
//! поиск по типу/имени/языку, загрузка/размер ресурса, перечисление
//! типов/имён/языков.
//!
//! PASS 1: парсинг ресурсов реальный и байт-в-байт по срезу байт
//! (dir walks, named/id lookup, `#123` через atoi, LANG_NEUTRAL fallback).
//! В C `root` — сырой указатель на начало resource dir, в Rust срез
//! начинается там же, все смещения возвращаются относительно него.
//! Резолв hmod -> модуль (WINE_MODREF/PE_MODREF, `MODULE32_LookupHMODULE`)
//! вынесен за локальный trait [`ModuleLookup`] (стаб). Типы, дублирующиеся
//! в других батчах, помечены `dedup`.

// ---------------------------------------------------------------- константы / размеры
pub const IMAGE_RESOURCE_NAME_IS_STRING: u32 = 0x8000_0000;
pub const IMAGE_RESOURCE_DATA_IS_DIRECTORY: u32 = 0x8000_0000;
pub const IMAGE_RESOURCE_DIRECTORY_SIZE: usize = 16;
pub const IMAGE_RESOURCE_DIRECTORY_ENTRY_SIZE: usize = 8;
pub const IMAGE_RESOURCE_DATA_ENTRY_SIZE: usize = 16;

// ---------------------------------------------------------------- структуры PE (winnt.h)
// dedup: IMAGE_RESOURCE_DIRECTORY / _ENTRY / _DIR_STRING_U / _DATA_ENTRY — общие PE-типы.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImageResourceDirectory {
    pub characteristics: u32,
    pub time_date_stamp: u32,
    pub major_version: u16,
    pub minor_version: u16,
    pub number_of_named_entries: u16,
    pub number_of_id_entries: u16,
}

impl ImageResourceDirectory {
    pub fn parse(bytes: &[u8], offset: usize) -> Option<Self> {
        Some(Self {
            characteristics: read_u32(bytes, offset)?,
            time_date_stamp: read_u32(bytes, offset.checked_add(4)?)?,
            major_version: read_u16(bytes, offset.checked_add(8)?)?,
            minor_version: read_u16(bytes, offset.checked_add(10)?)?,
            number_of_named_entries: read_u16(bytes, offset.checked_add(12)?)?,
            number_of_id_entries: read_u16(bytes, offset.checked_add(14)?)?,
        })
    }
    pub fn total_entries(&self) -> usize {
        self.number_of_named_entries as usize + self.number_of_id_entries as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImageResourceDirectoryEntry {
    /// Сырое поле `u1` (Name / NameOffset|NameIsString<<31).
    pub name: u32,
    /// Сырое поле `u2` (OffsetToData / OffsetToDirectory|DataIsDirectory<<31).
    pub offset_to_data: u32,
}

impl ImageResourceDirectoryEntry {
    pub fn parse(bytes: &[u8], offset: usize) -> Option<Self> {
        Some(Self {
            name: read_u32(bytes, offset)?,
            offset_to_data: read_u32(bytes, offset.checked_add(4)?)?,
        })
    }
    pub fn name_is_string(&self) -> bool {
        self.name & IMAGE_RESOURCE_NAME_IS_STRING != 0
    }
    /// Биты 0..30 поля `u1.s.NameOffset` (C не проверяет NameIsString в lookup).
    pub fn name_offset(&self) -> u32 {
        self.name & !IMAGE_RESOURCE_NAME_IS_STRING
    }
    /// Поле `u1.Id` — младшее слово (так читают enum-колбэки и языки в C).
    pub fn id(&self) -> u16 {
        self.name as u16
    }
    pub fn data_is_directory(&self) -> bool {
        self.offset_to_data & IMAGE_RESOURCE_DATA_IS_DIRECTORY != 0
    }
    /// Биты 0..30 поля `u2.s.OffsetToDirectory` — его и возвращает C как указатель.
    pub fn offset_to_directory(&self) -> u32 {
        self.offset_to_data & !IMAGE_RESOURCE_DATA_IS_DIRECTORY
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImageResourceDirStringU {
    pub length: u16,
    pub name_string: Vec<u16>,
}

impl ImageResourceDirStringU {
    pub fn parse(bytes: &[u8], offset: usize) -> Option<Self> {
        let (length, name_string) = decode_dir_string(bytes, offset)?;
        Some(Self { length, name_string })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImageResourceDataEntry {
    pub offset_to_data: u32,
    pub size: u32,
    pub code_page: u32,
    pub resource_handle: u32,
}

impl ImageResourceDataEntry {
    pub fn parse(bytes: &[u8], offset: usize) -> Option<Self> {
        Some(Self {
            offset_to_data: read_u32(bytes, offset)?,
            size: read_u32(bytes, offset.checked_add(4)?)?,
            code_page: read_u32(bytes, offset.checked_add(8)?)?,
            resource_handle: read_u32(bytes, offset.checked_add(12)?)?,
        })
    }
}

// ---------------------------------------------------------------- имена ресурсов
// dedup: ResourceName/ResourceNameA — минимальная локальная модель LPCWSTR/LPCSTR,
// где, как в C, указатель с HIWORD==0 означает целочисленный ID.
// C: LPCWSTR name; HIWORD(name) != 0 -> широкая строка, иначе (DWORD)name — ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceName<'a> {
    Id(u32),
    Wide(&'a [u16]),
}

// dedup: см. выше (LPCSTR вариант; байты C-строки без завершающего NUL).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceNameA<'a> {
    Id(u32),
    Narrow(&'a [u8]),
}

/// Значение, передаваемое W-колбэкам перечисления: строка (IMAGE_RESOURCE_DIR_STRING_U.NameString)
/// либо ID (младшее слово `u1.Id`, как кастит C к LPWSTR).
// dedup: минимальная локальная модель.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceEntryName<'a> {
    Id(u32),
    Name(&'a [u16]),
}

/// То же для A-колбэков (C конвертирует WtoA через HEAP_strdupWtoA).
// dedup: минимальная локальная модель.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceEntryNameA<'a> {
    Id(u32),
    Name(&'a [u8]),
}

// ---------------------------------------------------------------- резолв модуля (стаб OS)
// dedup: PeModule — минимум из PE_MODREF (pe_resource) + WINE_MODREF.module.
#[derive(Debug, Clone, Copy)]
pub struct PeModule<'a> {
    /// Начало resource directory модуля (C: `pem->pe_resource`).
    pub resource: &'a [u8],
    /// База загруженного модуля (C: `wm->module`), прибавляется в PE_LoadResource.
    pub module_base: usize,
}

/// Стаб таблиц модулей Wine. `None` = HMODULE32toPE_MODREF вернул NULL
/// (модуль не найден / не PE) или `pe_resource` пуст — оба случая C сводит к FALSE/0.
pub trait ModuleLookup {
    type Handle: Copy;
    fn pe_module<'a>(&'a self, hmod: Self::Handle) -> Option<PeModule<'a>>;
}

/// C `HMODULE32toPE_MODREF`: только для PE-модулей, иначе NULL.
pub fn hmodule32_to_pe_modref<L: ModuleLookup>(lookup: &L, hmod: L::Handle) -> Option<PeModule<'_>> {
    lookup.pe_module(hmod)
}

// ---------------------------------------------------------------- низкоуровневое чтение
fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let b = bytes.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let b = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn entry_at(root: &[u8], dir_offset: usize, index: usize) -> Option<ImageResourceDirectoryEntry> {
    let off = dir_offset
        .checked_add(IMAGE_RESOURCE_DIRECTORY_SIZE)?
        .checked_add(index.checked_mul(IMAGE_RESOURCE_DIRECTORY_ENTRY_SIZE)?)?;
    ImageResourceDirectoryEntry::parse(root, off)
}

fn decode_dir_string(bytes: &[u8], offset: usize) -> Option<(u16, Vec<u16>)> {
    let length = read_u16(bytes, offset)?;
    let start = offset.checked_add(2)?;
    let end = start.checked_add((length as usize).checked_mul(2)?)?;
    let raw = bytes.get(start..end)?;
    let mut units = Vec::with_capacity(length as usize);
    for pair in raw.chunks_exact(2) {
        units.push(u16::from_le_bytes([pair[0], pair[1]]));
    }
    Some((length, units))
}

/// C `wcsnicmp(a, b, len) == 0` при уже проверенном равенстве длин: towlower по кодовым единицам.
fn wide_eq_ignore_case(a: &[u16], b: &[u16]) -> bool {
    a.len() == b.len() && a.iter().zip(b.iter()).all(|(&x, &y)| fold_wide(x) == fold_wide(y))
}

fn fold_wide(w: u16) -> u32 {
    match char::from_u32(w as u32) {
        Some(c) => c.to_lowercase().next().map(|c| c as u32).unwrap_or(w as u32),
        None => w as u32,
    }
}

/// C `atoi` по уже обрезанным буфером данным `lstrcpynWtoA(buf, name+1, 10)` первым 9 символам.
fn atoi_wide(units: &[u16]) -> i32 {
    let mut i = 0;
    while i < units.len() && matches!(units[i], 0x09..=0x0D | 0x20) {
        i += 1;
    }
    let mut negative = false;
    if i < units.len() && (units[i] == b'+' as u16 || units[i] == b'-' as u16) {
        negative = units[i] == b'-' as u16;
        i += 1;
    }
    let mut value: i32 = 0;
    let mut any = false;
    while i < units.len() && (b'0' as u16..=b'9' as u16).contains(&units[i]) {
        value = value.wrapping_mul(10).wrapping_add((units[i] - b'0' as u16) as i32);
        any = true;
        i += 1;
    }
    if !any {
        return 0;
    }
    if negative { value.wrapping_neg() } else { value }
}

/// ID-ветка GetResDirEntryW: записи после named, сравнение полного DWORD `u1.Name`.
fn lookup_id(
    root: &[u8],
    dir_offset: usize,
    id: u32,
    allowdefault: bool,
) -> Option<usize> {
    let dir = ImageResourceDirectory::parse(root, dir_offset)?;
    let named = dir.number_of_named_entries as usize;
    for i in 0..dir.number_of_id_entries as usize {
        let entry = entry_at(root, dir_offset, named + i)?;
        if entry.name == id {
            return Some(entry.offset_to_directory() as usize);
        }
    }
    // C: просто первая запись, если default не найден (только для name==0).
    if allowdefault && id == 0 && dir.number_of_id_entries > 0 {
        let entry = entry_at(root, dir_offset, named)?;
        return Some(entry.offset_to_directory() as usize);
    }
    None
}

// ---------------------------------------------------------------- GetResDirEntryW/A
/// Один уровень дерева ресурсов. Возвращает смещение от начала `root`
/// (C: `root + OffsetToDirectory`, бит DataIsDirectory при этом отрезается
/// битовым полем, сама проверка флага в C не делается).
pub fn get_res_dir_entry_w(
    root: &[u8],
    dir_offset: usize,
    name: ResourceName<'_>,
    allowdefault: bool,
) -> Option<usize> {
    match name {
        ResourceName::Id(id) => lookup_id(root, dir_offset, id, allowdefault),
        ResourceName::Wide(name) => {
            // C: if (name[0]=='#') -> lstrcpynWtoA(buf,name+1,10); atoi(buf); рекурсия как ID.
            // Буфер на 10 байт берёт максимум 9 символов после '#'.
            if name.first() == Some(&(b'#' as u16)) {
                let tail = &name[1..(name.len().min(9 + 1))];
                let id = atoi_wide(tail) as u32;
                // Отклонение от C: при ID >= 0x10000 рекурсия в C ушла бы
                // в named-ветку по мусорному указателю; здесь всегда ID-lookup.
                return lookup_id(root, dir_offset, id, allowdefault);
            }
            let dir = ImageResourceDirectory::parse(root, dir_offset)?;
            for i in 0..dir.number_of_named_entries as usize {
                let entry = entry_at(root, dir_offset, i)?;
                // C безусловно трактует named-секцию как строки (NameOffset = биты 0..30).
                let (length, units) = decode_dir_string(root, entry.name_offset() as usize)?;
                if name.len() != length as usize {
                    continue;
                }
                if wide_eq_ignore_case(name, &units) {
                    return Some(entry.offset_to_directory() as usize);
                }
            }
            None
        }
    }
}

/// C `GetResDirEntryA`: Narrow конвертируется AtoW (байт -> u16), Id идёт как есть.
pub fn get_res_dir_entry_a(
    root: &[u8],
    dir_offset: usize,
    name: ResourceNameA<'_>,
    allowdefault: bool,
) -> Option<usize> {
    match name {
        ResourceNameA::Id(id) => get_res_dir_entry_w(root, dir_offset, ResourceName::Id(id), allowdefault),
        ResourceNameA::Narrow(bytes) => {
            let wide: Vec<u16> = bytes.iter().map(|&b| b as u16).collect();
            get_res_dir_entry_w(root, dir_offset, ResourceName::Wide(&wide), allowdefault)
        }
    }
}

// ---------------------------------------------------------------- PE_FindResourceExW
/// Ход C: уровень типа -> уровень имени -> уровень языка; если язык не найден —
/// `(LPCWSTR)0` с allowdefault=TRUE (LANG_NEUTRAL/first). Возвращает смещение
/// IMAGE_RESOURCE_DATA_ENTRY от начала root (C HANDLE).
pub fn pe_find_resource_ex_w(
    root: &[u8],
    name: ResourceName<'_>,
    type_: ResourceName<'_>,
    lang: u16,
) -> Option<usize> {
    let level = get_res_dir_entry_w(root, 0, type_, false)?;
    let level = get_res_dir_entry_w(root, level, name, false)?;
    match get_res_dir_entry_w(root, level, ResourceName::Id(lang as u32), false) {
        Some(found) => Some(found),
        None => get_res_dir_entry_w(root, level, ResourceName::Id(0), true),
    }
}

pub fn pe_find_resource_ex_w_for_module<L: ModuleLookup>(
    lookup: &L,
    hmod: L::Handle,
    name: ResourceName<'_>,
    type_: ResourceName<'_>,
    lang: u16,
) -> Option<usize> {
    let module = lookup.pe_module(hmod)?;
    pe_find_resource_ex_w(module.resource, name, type_, lang)
}

// ---------------------------------------------------------------- PE_LoadResource / PE_SizeofResource
fn load_resource_offset(root: &[u8], h_rsrc: Option<usize>) -> Option<usize> {
    let entries_offset = h_rsrc?;
    let entry = ImageResourceDataEntry::parse(root, entries_offset)?;
    Some(entry.offset_to_data as usize)
}

/// C `PE_LoadResource`: `module + ((PIMAGE_RESOURCE_DATA_ENTRY)hRsrc)->OffsetToData`.
/// Здесь возвращается только смещение (прибавить базу модуля — в `_for_module`),
/// 0 при отсутствующем/неразобранном hRsrc.
pub fn pe_load_resource(root: &[u8], h_rsrc: Option<usize>) -> usize {
    load_resource_offset(root, h_rsrc).unwrap_or(0)
}

pub fn pe_load_resource_for_module<L: ModuleLookup>(
    lookup: &L,
    hmod: L::Handle,
    h_rsrc: Option<usize>,
) -> usize {
    let module = match lookup.pe_module(hmod) {
        Some(m) => m,
        None => return 0,
    };
    match load_resource_offset(module.resource, h_rsrc) {
        Some(off) => module.module_base.wrapping_add(off),
        None => 0,
    }
}

/// C `PE_SizeofResource`: поле Size data entry, 0 если hRsrc пуст. hModule не используется.
pub fn pe_sizeof_resource(root: &[u8], h_rsrc: Option<usize>) -> u32 {
    let off = match h_rsrc {
        Some(o) => o,
        None => return 0,
    };
    ImageResourceDataEntry::parse(root, off).map(|e| e.size).unwrap_or(0)
}

pub fn pe_sizeof_resource_for_module<L: ModuleLookup>(
    lookup: &L,
    hmod: L::Handle,
    h_rsrc: Option<usize>,
) -> u32 {
    match lookup.pe_module(hmod) {
        // Отклонение от C: там hModule игнорируется и Size читается по любому
        // непустому hRsrc; здесь без разрешённого модуля читать root негде.
        Some(m) => pe_sizeof_resource(m.resource, h_rsrc),
        None => 0,
    }
}

// ---------------------------------------------------------------- перечисление: внутренности
fn entry_value_w<'a>(
    root: &[u8],
    entry: &ImageResourceDirectoryEntry,
    decoded: &'a mut Vec<u16>,
) -> Option<ResourceEntryName<'a>> {
    if entry.name_is_string() {
        let (_, units) = decode_dir_string(root, entry.name_offset() as usize)?;
        *decoded = units;
        Some(ResourceEntryName::Name(decoded.as_slice()))
    } else {
        Some(ResourceEntryName::Id(entry.id() as u32))
    }
}

fn entry_value_a<'a>(
    root: &[u8],
    entry: &ImageResourceDirectoryEntry,
    decoded_w: &'a mut Vec<u16>,
    decoded_a: &'a mut Vec<u8>,
) -> Option<ResourceEntryNameA<'a>> {
    if entry.name_is_string() {
        let (_, units) = decode_dir_string(root, entry.name_offset() as usize)?;
        // HEAP_strdupWtoA (CP_ACP): кодовые единицы > 0xFF заменяются на '?'.
        *decoded_a = units
            .iter()
            .map(|&u| if u <= 0xFF { u as u8 } else { b'?' })
            .collect();
        *decoded_w = units;
        Some(ResourceEntryNameA::Name(decoded_a.as_slice()))
    } else {
        Some(ResourceEntryNameA::Id(entry.id() as u32))
    }
}

// ---------------------------------------------------------------- PE_EnumResourceTypesA/W
pub fn pe_enum_resource_types_w<F, L>(root: Option<&[u8]>, mut cb: F, lparam: L) -> bool
where
    F: FnMut(ResourceEntryName<'_>, L) -> bool,
    L: Copy,
{
    let root = match root {
        Some(r) => r,
        None => return false,
    };
    let dir = match ImageResourceDirectory::parse(root, 0) {
        Some(d) => d,
        None => return false,
    };
    let mut ret = false;
    let mut decoded = Vec::new();
    for i in 0..dir.total_entries() {
        let entry = match entry_at(root, 0, i) {
            Some(e) => e,
            None => {
                ret = false;
                break;
            }
        };
        let value = match entry_value_w(root, &entry, &mut decoded) {
            Some(v) => v,
            None => {
                ret = false;
                break;
            }
        };
        ret = cb(value, lparam);
        if !ret {
            break;
        }
    }
    ret
}

pub fn pe_enum_resource_types_a<F, L>(root: Option<&[u8]>, mut cb: F, lparam: L) -> bool
where
    F: FnMut(ResourceEntryNameA<'_>, L) -> bool,
    L: Copy,
{
    let root = match root {
        Some(r) => r,
        None => return false,
    };
    let dir = match ImageResourceDirectory::parse(root, 0) {
        Some(d) => d,
        None => return false,
    };
    let mut ret = false;
    let mut decoded_w = Vec::new();
    let mut decoded_a = Vec::new();
    for i in 0..dir.total_entries() {
        let entry = match entry_at(root, 0, i) {
            Some(e) => e,
            None => {
                ret = false;
                break;
            }
        };
        let value = match entry_value_a(root, &entry, &mut decoded_w, &mut decoded_a) {
            Some(v) => v,
            None => {
                ret = false;
                break;
            }
        };
        ret = cb(value, lparam);
        if !ret {
            break;
        }
    }
    ret
}

pub fn pe_enum_resource_types_w_for_module<Lk, F, L>(
    lookup: &Lk,
    hmod: Lk::Handle,
    cb: F,
    lparam: L,
) -> bool
where
    Lk: ModuleLookup,
    F: FnMut(Lk::Handle, ResourceEntryName<'_>, L) -> bool,
    L: Copy,
{
    let mut cb = cb;
    let module = match lookup.pe_module(hmod) {
        Some(m) => m,
        None => return false,
    };
    pe_enum_resource_types_w(Some(module.resource), |name, lp| cb(hmod, name, lp), lparam)
}

pub fn pe_enum_resource_types_a_for_module<Lk, F, L>(
    lookup: &Lk,
    hmod: Lk::Handle,
    cb: F,
    lparam: L,
) -> bool
where
    Lk: ModuleLookup,
    F: FnMut(Lk::Handle, ResourceEntryNameA<'_>, L) -> bool,
    L: Copy,
{
    let mut cb = cb;
    let module = match lookup.pe_module(hmod) {
        Some(m) => m,
        None => return false,
    };
    pe_enum_resource_types_a(Some(module.resource), |name, lp| cb(hmod, name, lp), lparam)
}

// ---------------------------------------------------------------- PE_EnumResourceNamesA/W
pub fn pe_enum_resource_names_w<F, L>(
    root: Option<&[u8]>,
    type_: ResourceName<'_>,
    mut cb: F,
    lparam: L,
) -> bool
where
    F: FnMut(ResourceName<'_>, ResourceEntryName<'_>, L) -> bool,
    L: Copy,
{
    let root = match root {
        Some(r) => r,
        None => return false,
    };
    let dir_offset = match get_res_dir_entry_w(root, 0, type_, false) {
        Some(o) => o,
        None => return false,
    };
    let dir = match ImageResourceDirectory::parse(root, dir_offset) {
        Some(d) => d,
        None => return false,
    };
    let mut ret = false;
    let mut decoded = Vec::new();
    for i in 0..dir.total_entries() {
        let entry = match entry_at(root, dir_offset, i) {
            Some(e) => e,
            None => {
                ret = false;
                break;
            }
        };
        let value = match entry_value_w(root, &entry, &mut decoded) {
            Some(v) => v,
            None => {
                ret = false;
                break;
            }
        };
        ret = cb(type_, value, lparam);
        if !ret {
            break;
        }
    }
    ret
}

pub fn pe_enum_resource_names_a<F, L>(
    root: Option<&[u8]>,
    type_: ResourceNameA<'_>,
    mut cb: F,
    lparam: L,
) -> bool
where
    F: FnMut(ResourceNameA<'_>, ResourceEntryNameA<'_>, L) -> bool,
    L: Copy,
{
    let root = match root {
        Some(r) => r,
        None => return false,
    };
    let dir_offset = match get_res_dir_entry_a(root, 0, type_, false) {
        Some(o) => o,
        None => return false,
    };
    let dir = match ImageResourceDirectory::parse(root, dir_offset) {
        Some(d) => d,
        None => return false,
    };
    let mut ret = false;
    let mut decoded_w = Vec::new();
    let mut decoded_a = Vec::new();
    for i in 0..dir.total_entries() {
        let entry = match entry_at(root, dir_offset, i) {
            Some(e) => e,
            None => {
                ret = false;
                break;
            }
        };
        let value = match entry_value_a(root, &entry, &mut decoded_w, &mut decoded_a) {
            Some(v) => v,
            None => {
                ret = false;
                break;
            }
        };
        ret = cb(type_, value, lparam);
        if !ret {
            break;
        }
    }
    ret
}

pub fn pe_enum_resource_names_w_for_module<Lk, F, L>(
    lookup: &Lk,
    hmod: Lk::Handle,
    type_: ResourceName<'_>,
    cb: F,
    lparam: L,
) -> bool
where
    Lk: ModuleLookup,
    F: FnMut(Lk::Handle, ResourceName<'_>, ResourceEntryName<'_>, L) -> bool,
    L: Copy,
{
    let mut cb = cb;
    let module = match lookup.pe_module(hmod) {
        Some(m) => m,
        None => return false,
    };
    pe_enum_resource_names_w(Some(module.resource), type_, |t, n, lp| cb(hmod, t, n, lp), lparam)
}

pub fn pe_enum_resource_names_a_for_module<Lk, F, L>(
    lookup: &Lk,
    hmod: Lk::Handle,
    type_: ResourceNameA<'_>,
    cb: F,
    lparam: L,
) -> bool
where
    Lk: ModuleLookup,
    F: FnMut(Lk::Handle, ResourceNameA<'_>, ResourceEntryNameA<'_>, L) -> bool,
    L: Copy,
{
    let mut cb = cb;
    let module = match lookup.pe_module(hmod) {
        Some(m) => m,
        None => return false,
    };
    pe_enum_resource_names_a(Some(module.resource), type_, |t, n, lp| cb(hmod, t, n, lp), lparam)
}

// ---------------------------------------------------------------- PE_EnumResourceLanguagesA/W
// ВАЖНО (дословно из C): ход уровней здесь — сначала name, потом type,
// в отличие от PE_FindResourceExW (type -> name). Порядок сохранён как в оригинале.

pub fn pe_enum_resource_languages_w<F, L>(
    root: Option<&[u8]>,
    name: ResourceName<'_>,
    type_: ResourceName<'_>,
    mut cb: F,
    lparam: L,
) -> bool
where
    F: FnMut(ResourceName<'_>, ResourceName<'_>, u16, L) -> bool,
    L: Copy,
{
    let root = match root {
        Some(r) => r,
        None => return false,
    };
    let level = match get_res_dir_entry_w(root, 0, name, false) {
        Some(o) => o,
        None => return false,
    };
    let dir_offset = match get_res_dir_entry_w(root, level, type_, false) {
        Some(o) => o,
        None => return false,
    };
    let dir = match ImageResourceDirectory::parse(root, dir_offset) {
        Some(d) => d,
        None => return false,
    };
    let mut ret = false;
    for i in 0..dir.total_entries() {
        let entry = match entry_at(root, dir_offset, i) {
            Some(e) => e,
            None => {
                ret = false;
                break;
            }
        };
        // C: языки — просто ID (младшее слово u1.Id).
        ret = cb(name, type_, entry.id(), lparam);
        if !ret {
            break;
        }
    }
    ret
}

pub fn pe_enum_resource_languages_a<F, L>(
    root: Option<&[u8]>,
    name: ResourceNameA<'_>,
    type_: ResourceNameA<'_>,
    mut cb: F,
    lparam: L,
) -> bool
where
    F: FnMut(ResourceNameA<'_>, ResourceNameA<'_>, u16, L) -> bool,
    L: Copy,
{
    let root = match root {
        Some(r) => r,
        None => return false,
    };
    let level = match get_res_dir_entry_a(root, 0, name, false) {
        Some(o) => o,
        None => return false,
    };
    let dir_offset = match get_res_dir_entry_a(root, level, type_, false) {
        Some(o) => o,
        None => return false,
    };
    let dir = match ImageResourceDirectory::parse(root, dir_offset) {
        Some(d) => d,
        None => return false,
    };
    let mut ret = false;
    for i in 0..dir.total_entries() {
        let entry = match entry_at(root, dir_offset, i) {
            Some(e) => e,
            None => {
                ret = false;
                break;
            }
        };
        ret = cb(name, type_, entry.id(), lparam);
        if !ret {
            break;
        }
    }
    ret
}

pub fn pe_enum_resource_languages_w_for_module<Lk, F, L>(
    lookup: &Lk,
    hmod: Lk::Handle,
    name: ResourceName<'_>,
    type_: ResourceName<'_>,
    cb: F,
    lparam: L,
) -> bool
where
    Lk: ModuleLookup,
    F: FnMut(Lk::Handle, ResourceName<'_>, ResourceName<'_>, u16, L) -> bool,
    L: Copy,
{
    let mut cb = cb;
    let module = match lookup.pe_module(hmod) {
        Some(m) => m,
        None => return false,
    };
    pe_enum_resource_languages_w(Some(module.resource), name, type_, |n, t, lang, lp| {
        cb(hmod, n, t, lang, lp)
    }, lparam)
}

pub fn pe_enum_resource_languages_a_for_module<Lk, F, L>(
    lookup: &Lk,
    hmod: Lk::Handle,
    name: ResourceNameA<'_>,
    type_: ResourceNameA<'_>,
    cb: F,
    lparam: L,
) -> bool
where
    Lk: ModuleLookup,
    F: FnMut(Lk::Handle, ResourceNameA<'_>, ResourceNameA<'_>, u16, L) -> bool,
    L: Copy,
{
    let mut cb = cb;
    let module = match lookup.pe_module(hmod) {
        Some(m) => m,
        None => return false,
    };
    pe_enum_resource_languages_a(Some(module.resource), name, type_, |n, t, lang, lp| {
        cb(hmod, n, t, lang, lp)
    }, lparam)
}

// ---------------------------------------------------------------- тесты
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn put_u16(buf: &mut [u8], off: usize, v: u16) {
        buf[off..off + 2].copy_from_slice(&v.to_le_bytes());
    }
    fn put_u32(buf: &mut [u8], off: usize, v: u32) {
        buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn put_dir(buf: &mut [u8], off: usize, named: u16, ids: u16) {
        put_u32(buf, off, 0);
        put_u32(buf, off + 4, 0);
        put_u16(buf, off + 8, 0);
        put_u16(buf, off + 10, 0);
        put_u16(buf, off + 12, named);
        put_u16(buf, off + 14, ids);
    }
    fn put_entry(buf: &mut [u8], dir_off: usize, idx: usize, name_raw: u32, target_raw: u32) {
        let off = dir_off + 16 + idx * 8;
        put_u32(buf, off, name_raw);
        put_u32(buf, off + 4, target_raw);
    }
    fn put_str_u(buf: &mut [u8], off: usize, s: &[u16]) {
        put_u16(buf, off, s.len() as u16);
        for (i, u) in s.iter().enumerate() {
            put_u16(buf, off + 2 + i * 2, *u);
        }
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }
    fn dir_target(off: u32) -> u32 {
        off | IMAGE_RESOURCE_DATA_IS_DIRECTORY
    }

    // Раскладка фикстуры (все смещения от корня):
    //  0x00 root dir: named "MYTYPE"->0x80, id 10->0x80
    //  0x80 names dir: named "MYNAME"->0xC0, id 1->0xC0
    //  0xC0 lang dir: id 0x409->DATA_ENTRY 0x100, id 0x407->0x100 (первая запись 0x409)
    //  0x100 data entry: OffsetToData=0x2000, Size=123
    //  0x180 строки: "MYTYPE" @0x180, "MYNAME" @0x190
    //  0x1A0 id-dir: id 123->0xC0, id 5->0xC0 (для '#123' и allowdefault)
    fn fixture() -> Vec<u8> {
        let mut buf = vec![0u8; 0x400];
        put_dir(&mut buf, 0x00, 1, 1);
        put_entry(&mut buf, 0x00, 0, 0x180 | IMAGE_RESOURCE_NAME_IS_STRING, dir_target(0x80));
        put_entry(&mut buf, 0x00, 1, 10, dir_target(0x80));

        put_dir(&mut buf, 0x80, 1, 1);
        put_entry(&mut buf, 0x80, 0, 0x190 | IMAGE_RESOURCE_NAME_IS_STRING, dir_target(0xC0));
        put_entry(&mut buf, 0x80, 1, 1, dir_target(0xC0));

        put_dir(&mut buf, 0xC0, 0, 2);
        put_entry(&mut buf, 0xC0, 0, 0x409, 0x100);
        put_entry(&mut buf, 0xC0, 1, 0x407, 0x100);

        put_u32(&mut buf, 0x100, 0x2000);
        put_u32(&mut buf, 0x104, 123);
        put_u32(&mut buf, 0x108, 0);
        put_u32(&mut buf, 0x10C, 0);

        put_str_u(&mut buf, 0x180, &wide("MYTYPE"));
        put_str_u(&mut buf, 0x190, &wide("MYNAME"));

        put_dir(&mut buf, 0x1A0, 0, 2);
        put_entry(&mut buf, 0x1A0, 0, 123, dir_target(0xC0));
        put_entry(&mut buf, 0x1A0, 1, 5, dir_target(0xC0));
        buf
    }

    #[test]
    fn parses_structs_byte_exact() {
        let buf = fixture();
        let root = ImageResourceDirectory::parse(&buf, 0).unwrap();
        assert_eq!(root.number_of_named_entries, 1);
        assert_eq!(root.number_of_id_entries, 1);
        assert_eq!(root.total_entries(), 2);

        let e0 = ImageResourceDirectoryEntry::parse(&buf, 16).unwrap();
        assert!(e0.name_is_string());
        assert_eq!(e0.name_offset(), 0x180);
        assert!(e0.data_is_directory());
        assert_eq!(e0.offset_to_directory(), 0x80);
        let e1 = ImageResourceDirectoryEntry::parse(&buf, 24).unwrap();
        assert!(!e1.name_is_string());
        assert_eq!(e1.id(), 10);

        let s = ImageResourceDirStringU::parse(&buf, 0x180).unwrap();
        assert_eq!(s.length, 6);
        assert_eq!(s.name_string, wide("MYTYPE"));

        let d = ImageResourceDataEntry::parse(&buf, 0x100).unwrap();
        assert_eq!(d.offset_to_data, 0x2000);
        assert_eq!(d.size, 123);
        assert!(ImageResourceDirectory::parse(&buf, 0x3FF).is_none());
    }

    #[test]
    fn named_lookup_case_insensitive_and_length() {
        let buf = fixture();
        let q = wide("mytype");
        assert_eq!(get_res_dir_entry_w(&buf, 0, ResourceName::Wide(&q), false), Some(0x80));
        let q2 = wide("MYTYP");
        assert_eq!(get_res_dir_entry_w(&buf, 0, ResourceName::Wide(&q2), false), None);
        let q3 = wide("NOPE");
        assert_eq!(get_res_dir_entry_w(&buf, 0, ResourceName::Wide(&q3), false), None);
        // A-вариант
        assert_eq!(
            get_res_dir_entry_a(&buf, 0, ResourceNameA::Narrow(b"MyTyPe"), false),
            Some(0x80)
        );
    }

    #[test]
    fn id_lookup_and_hash_and_default() {
        let buf = fixture();
        assert_eq!(get_res_dir_entry_w(&buf, 0, ResourceName::Id(10), false), Some(0x80));
        assert_eq!(get_res_dir_entry_w(&buf, 0, ResourceName::Id(11), false), None);

        let hash = wide("#123");
        assert_eq!(get_res_dir_entry_w(&buf, 0x1A0, ResourceName::Wide(&hash), false), Some(0xC0));
        // atoi: ведущие пробелы/знак, хвост после цифр игнорируется
        let hash2 = wide("#  +5xyz");
        assert_eq!(get_res_dir_entry_w(&buf, 0x1A0, ResourceName::Wide(&hash2), false), Some(0xC0));
        let hash3 = wide("#abc");
        assert_eq!(get_res_dir_entry_w(&buf, 0x1A0, ResourceName::Wide(&hash3), false), None);

        // allowdefault: только при name==0 и только если записи есть
        assert_eq!(get_res_dir_entry_w(&buf, 0x1A0, ResourceName::Id(0), true), Some(0xC0));
        assert_eq!(get_res_dir_entry_w(&buf, 0x1A0, ResourceName::Id(0), false), None);
        assert_eq!(get_res_dir_entry_w(&buf, 0x1A0, ResourceName::Id(5), true), Some(0xC0));
    }

    #[test]
    fn find_resource_walks_type_name_lang_with_neutral_fallback() {
        let buf = fixture();
        let ty = wide("MYTYPE");
        let nm = wide("MYNAME");
        assert_eq!(
            pe_find_resource_ex_w(&buf, ResourceName::Wide(&nm), ResourceName::Wide(&ty), 0x409),
            Some(0x100)
        );
        // язык 0x411 не найден -> fallback Id(0)+allowdefault -> первая запись (0x409)
        assert_eq!(
            pe_find_resource_ex_w(&buf, ResourceName::Wide(&nm), ResourceName::Wide(&ty), 0x411),
            Some(0x100)
        );
        // по ID на обоих уровнях
        assert_eq!(
            pe_find_resource_ex_w(&buf, ResourceName::Id(1), ResourceName::Id(10), 0x407),
            Some(0x100)
        );
        let bad = wide("BAD");
        assert_eq!(
            pe_find_resource_ex_w(&buf, ResourceName::Wide(&bad), ResourceName::Wide(&ty), 0x409),
            None
        );
    }

    #[test]
    fn load_and_sizeof_resource() {
        let buf = fixture();
        assert_eq!(pe_load_resource(&buf, Some(0x100)), 0x2000);
        assert_eq!(pe_load_resource(&buf, None), 0);
        assert_eq!(pe_load_resource(&buf, Some(0x3FF)), 0);
        assert_eq!(pe_sizeof_resource(&buf, Some(0x100)), 123);
        assert_eq!(pe_sizeof_resource(&buf, None), 0);
    }

    #[test]
    fn enum_types_w_collects_and_stops() {
        let buf = fixture();
        let seen: Cell<u32> = Cell::new(0);
        let mut names: Vec<Vec<u16>> = Vec::new();
        let mut ids: Vec<u32> = Vec::new();
        let ret = pe_enum_resource_types_w(
            Some(&buf),
            |v, _lp: i32| {
                seen.set(seen.get() + 1);
                match v {
                    ResourceEntryName::Name(n) => names.push(n.to_vec()),
                    ResourceEntryName::Id(i) => ids.push(i),
                }
                true
            },
            0i32,
        );
        assert!(ret);
        assert_eq!(seen.get(), 2);
        assert_eq!(names, vec![wide("MYTYPE")]);
        assert_eq!(ids, vec![10]);

        // ранний FALSE останавливает перечисление и возвращает false
        let count: Cell<u32> = Cell::new(0);
        let ret = pe_enum_resource_types_w(
            Some(&buf),
            |_v, _lp: i32| {
                count.set(count.get() + 1);
                false
            },
            0i32,
        );
        assert!(!ret);
        assert_eq!(count.get(), 1);

        // пустой/отсутствующий ресурс — false без вызовов
        assert!(!pe_enum_resource_types_w(None::<&[u8]>, |_, _lp: i32| true, 0i32));
        let mut empty = vec![0u8; 16];
        put_dir(&mut empty, 0, 0, 0);
        let ret = pe_enum_resource_types_w(Some(&empty), |_, _lp: i32| true, 0i32);
        assert!(!ret); // C: ret остаётся FALSE при нуле записей
    }

    #[test]
    fn enum_names_a_and_types_a_convert() {
        let buf = fixture();
        let mut got: Vec<Vec<u8>> = Vec::new();
        let mut got_ids: Vec<u32> = Vec::new();
        let ret = pe_enum_resource_names_a(
            Some(&buf),
            ResourceNameA::Narrow(b"MYTYPE"),
            |_t, v, _lp: i32| {
                match v {
                    ResourceEntryNameA::Name(n) => got.push(n.to_vec()),
                    ResourceEntryNameA::Id(i) => got_ids.push(i),
                }
                true
            },
            0i32,
        );
        assert!(ret);
        assert_eq!(got, vec![b"MYNAME".to_vec()]);
        assert_eq!(got_ids, vec![1]);

        let mut types: Vec<Vec<u8>> = Vec::new();
        let ret = pe_enum_resource_types_a(
            Some(&buf),
            |v, _lp: i32| {
                if let ResourceEntryNameA::Name(n) = v {
                    types.push(n.to_vec());
                }
                true
            },
            0i32,
        );
        assert!(ret);
        assert_eq!(types, vec![b"MYTYPE".to_vec()]);
    }

    #[test]
    fn enum_languages_preserves_c_walk_order_name_then_type() {
        let buf = fixture();
        // В C EnumLanguages ходит name (корень = уровень типа), потом type.
        // Поэтому под реальную иерархию вызов — с "перевёрнутыми" аргументами.
        let first = wide("MYTYPE");
        let second = wide("MYNAME");
        let mut langs: Vec<u16> = Vec::new();
        let ret = pe_enum_resource_languages_w(
            Some(&buf),
            ResourceName::Wide(&first),
            ResourceName::Wide(&second),
            |_n, _t, lang, _lp: i32| {
                langs.push(lang);
                true
            },
            0i32,
        );
        assert!(ret);
        assert_eq!(langs, vec![0x409, 0x407]);

        // неперевёрнутый вызов в этой иерархии ничего не находит (как в C)
        let ret = pe_enum_resource_languages_w(
            Some(&buf),
            ResourceName::Wide(&second),
            ResourceName::Wide(&first),
            |_n, _t, _lang, _lp: i32| true,
            0i32,
        );
        assert!(!ret);
    }

    struct FakeLookup<'a> {
        resource: &'a [u8],
        base: usize,
        known: bool,
    }
    impl ModuleLookup for FakeLookup<'_> {
        type Handle = u32;
        fn pe_module<'a>(&'a self, hmod: u32) -> Option<PeModule<'a>> {
            if self.known && hmod == 7 {
                Some(PeModule { resource: self.resource, module_base: self.base })
            } else {
                None
            }
        }
    }

    #[test]
    fn module_trait_wrappers() {
        let buf = fixture();
        let lookup = FakeLookup { resource: &buf, base: 0x10000000, known: true };
        let ty = wide("MYTYPE");
        let nm = wide("MYNAME");
        assert_eq!(
            pe_find_resource_ex_w_for_module(&lookup, 7, ResourceName::Wide(&nm), ResourceName::Wide(&ty), 0x409),
            Some(0x100)
        );
        assert_eq!(pe_find_resource_ex_w_for_module(&lookup, 8, ResourceName::Wide(&nm), ResourceName::Wide(&ty), 0x409), None);
        assert_eq!(pe_load_resource_for_module(&lookup, 7, Some(0x100)), 0x10000000 + 0x2000);
        assert_eq!(pe_load_resource_for_module(&lookup, 8, Some(0x100)), 0);
        assert_eq!(pe_sizeof_resource_for_module(&lookup, 7, Some(0x100)), 123);
        assert!(hmodule32_to_pe_modref(&lookup, 7).is_some());
        assert!(hmodule32_to_pe_modref(&lookup, 9).is_none());

        let mut count = 0u32;
        let ret = pe_enum_resource_types_w_for_module(&lookup, 7, |_h, _v, _lp: i32| {
            count += 1;
            true
        }, 0i32);
        assert!(ret);
        assert_eq!(count, 2);
    }

    #[test]
    fn truncated_buffers_do_not_panic() {
        let buf = fixture();
        let short = &buf[..8];
        assert_eq!(get_res_dir_entry_w(short, 0, ResourceName::Id(10), true), None);
        let big = wide("MYTYPE");
        assert_eq!(get_res_dir_entry_w(short, 0, ResourceName::Wide(&big), false), None);
        assert_eq!(pe_find_resource_ex_w(short, ResourceName::Id(1), ResourceName::Id(10), 0x409), None);
        assert!(!pe_enum_resource_names_w(Some(short), ResourceName::Wide(&big), |_, _, _lp: i32| true, 0i32));
        assert_eq!(pe_sizeof_resource(short, Some(0x100)), 0);
    }
}
