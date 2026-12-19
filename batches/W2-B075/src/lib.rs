//! Порт `engine/server/sv_save.c` (Xash3D, save/restore) в Rust, PASS 1.
//!
//! Реальная (byte-exact) часть: буфер `SaveRestoreData`
//! (write/read/seek/rebase/rewind), framing файлов `.hl1` (SAVEFILE_HEADER),
//! `.hl2` (CLIENT_SAVEGAME_VERSION, секции decals/static/sounds/music),
//! `.hl3` (entity patch removes), `.sav` (SV_SaveGameSlot: JSAV-заголовок,
//! таблица токенов, перемотка на tokenSize, directory copy в конце) и парсинг
//! GameHeader-полей в `SV_GetComment`.
//!
//! DLL-зависимости (`pfnSave/pfNRestore/pfnSaveWriteFields/pfNReadFields`,
//! FS, мир) вынесены в локальные трейты [`FieldCodec`], [`ByteSink`],
//! [`ByteSource`], [`SaveFs`] и хуки восстановления. Конкретная реализация
//! конверта записи полей ([`StandardFieldCodec`]) — по `CSave::WriteFields`/
//! `CRestore::ReadFields` и парсеру `SV_GetComment`: заголовок записи
//! (short 4, short token имени), int actualCount, далее на непустое поле
//! short size/short nameToken/data; имена полей — как в C TYPEDESCRIPTION
//! (`mapName`, `skillLevel`, ...), а не snake_case Rust-полей.
//!
//! Типы, дублирующие общие движковые структуры (edict/entvars,
//! decallist/soundlist/static_entity, string_t), помечены `// dedup:`.

#![allow(clippy::too_many_arguments)]

use std::cmp::Ordering;
// Явный импорт: `use FieldType::*` ниже тянет вариант `FieldType::String`,
// который без этого затенял `std::string::String` везде (E0573/E0277).
use std::string::String;

// ---------------------------------------------------------------------------
// Константы sv_save.c / протоколов
// ---------------------------------------------------------------------------

/// little-endian "VALV"
pub const SAVEFILE_HEADER: i32 = (('V' as i32) << 24) + (('L' as i32) << 16) + (('A' as i32) << 8) + ('V' as i32);
/// little-endian "JSAV"
pub const SAVEGAME_HEADER: i32 = (('V' as i32) << 24) + (('A' as i32) << 16) + (('S' as i32) << 8) + ('J' as i32);
pub const SAVEGAME_VERSION: i32 = 0x0065;
pub const CLIENT_SAVEGAME_VERSION: i32 = 0x0068;

pub const SAVE_AGED_COUNT: i32 = 1;
pub const SAVENAME_LENGTH: usize = 128;

pub const LUMP_DECALS_OFFSET: usize = 0;
pub const LUMP_STATIC_OFFSET: usize = 1;
pub const LUMP_SOUNDS_OFFSET: usize = 2;
pub const LUMP_MUSIC_OFFSET: usize = 3;
pub const NUM_CLIENT_OFFSETS: usize = 4;

pub const MAX_LEVEL_CONNECTIONS: usize = 16;
pub const MAX_LIGHTSTYLES: usize = 256;
pub const MAX_STATIC_ENTITIES: usize = 512;
/// 128 + MAX_DYNAMIC_CHANNELS(28 + NUM_AMBIENTS=4)
pub const MAX_CHANNELS: usize = 160;
pub const MAX_STRING: usize = 256;
pub const CS_SIZE: usize = 64;
pub const CS_TIME: usize = 16;

// eiface.h: FENTTABLE_*
pub const FENTTABLE_PLAYER: i32 = 0x8000_0000u32 as i32;
pub const FENTTABLE_REMOVED: i32 = 0x4000_0000;
pub const FENTTABLE_MOVEABLE: i32 = 0x2000_0000;
pub const FENTTABLE_GLOBAL: i32 = 0x1000_0000;

// protocol.h: FDECAL_*
pub const FDECAL_PERMANENT: i32 = 0x01;
pub const FDECAL_USE_LANDMARK: i32 = 0x02;
pub const FDECAL_DONTSAVE: i32 = 0x04;
pub const FDECAL_STUDIO: i32 = 0x40;

// const.h (dedup)
pub const FL_CLIENT: i32 = 1 << 3;
pub const FL_KILLME: i32 = 1 << 30;
pub const CONTENTS_SOLID: i32 = -2;
pub const K_RENDER_NORMAL: u8 = 0;

// protocol.h: SND_*; sound.h: SND_STOP_LOOPING
pub const SND_VOLUME: i32 = 1 << 0;
pub const SND_ATTENUATION: i32 = 1 << 1;
pub const SND_LARGE_INDEX: i32 = 1 << 2;
pub const SND_PITCH: i32 = 1 << 3;
pub const SND_SENTENCE: i32 = 1 << 4;
pub const SND_STOP_LOOPING: i32 = 1 << 10;

pub const VOL_NORM: f32 = 1.0;
pub const ATTN_NONE: f32 = 0.0;
pub const PITCH_NORM: u8 = 100;
pub const SVC_RESTORESOUND: u8 = 19;

pub const FTYPEDESC_GLOBAL: i16 = 0x0001;

pub type Vec3 = [f32; 3];

// ---------------------------------------------------------------------------
// Мелкие хелперы фиксированных C-строк
// ---------------------------------------------------------------------------

/// Строка из фиксированного массива up to первого NUL (Q_strcmp-семантика).
pub fn fixed_str(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

/// Q_strncpy в предварительно занулённый/очередной dst: до dst.len()-1, хвост — нули.
pub fn copy_fixed(dst: &mut [u8], src: &str) {
    if dst.is_empty() {
        return;
    }
    let n = src.len().min(dst.len() - 1);
    dst[..n].copy_from_slice(&src.as_bytes()[..n]);
    for c in &mut dst[n..] {
        *c = 0;
    }
}

pub fn fixed_eq_ignore_case(a: &[u8], s: &str) -> bool {
    fixed_str(a).eq_ignore_ascii_case(s)
}

pub fn str_eq_ignore_case(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// Q_atoi: ведущие пробелы/знак/цифры.
pub fn q_atoi(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && (b[i] as char).is_whitespace() {
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        neg = b[i] == b'-';
        i += 1;
    }
    let mut v: i64 = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        v = v.saturating_mul(10).saturating_add((b[i] - b'0') as i64);
        i += 1;
    }
    (if neg { -v } else { v }) as i32
}

pub fn file_without_path(path: &str) -> &str {
    match path.rfind(['/', '\\']) {
        Some(i) => &path[i + 1..],
        None => path,
    }
}

fn read_u8_from(bytes: &[u8], pos: usize) -> u8 {
    bytes.get(pos).copied().unwrap_or(0)
}
fn read_i16_le(bytes: &[u8], pos: usize) -> Option<i16> {
    let b = bytes.get(pos..pos + 2)?;
    Some(i16::from_le_bytes([b[0], b[1]]))
}
fn read_i32_le(bytes: &[u8], pos: usize) -> Option<i32> {
    let b = bytes.get(pos..pos + 4)?;
    Some(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

// ---------------------------------------------------------------------------
// Типы заголовков/таблиц (dedup: eiface.h / render_api.h / server.h)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SaveFileSectionsInfo {
    pub n_bytes_symbols: i32,
    pub n_symbols: i32,
    pub n_bytes_data_headers: i32,
    pub n_bytes_data: i32,
}
impl SaveFileSectionsInfo {
    /// SumBytes()
    pub fn sum_bytes(&self) -> i32 {
        self.n_bytes_symbols + self.n_bytes_data_headers + self.n_bytes_data
    }
    pub fn to_bytes_le(&self) -> [u8; 16] {
        let mut o = [0u8; 16];
        o[0..4].copy_from_slice(&self.n_bytes_symbols.to_le_bytes());
        o[4..8].copy_from_slice(&self.n_symbols.to_le_bytes());
        o[8..12].copy_from_slice(&self.n_bytes_data_headers.to_le_bytes());
        o[12..16].copy_from_slice(&self.n_bytes_data.to_le_bytes());
        o
    }
    pub fn from_bytes_le(b: &[u8]) -> Self {
        Self {
            n_bytes_symbols: read_i32_le(b, 0).unwrap_or(0),
            n_symbols: read_i32_le(b, 4).unwrap_or(0),
            n_bytes_data_headers: read_i32_le(b, 8).unwrap_or(0),
            n_bytes_data: read_i32_le(b, 12).unwrap_or(0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClientSections {
    pub offsets: [i32; NUM_CLIENT_OFFSETS],
}
impl Default for ClientSections {
    fn default() -> Self {
        // Q_memset(&sections, -1, sizeof(sections))
        Self { offsets: [-1; NUM_CLIENT_OFFSETS] }
    }
}
impl ClientSections {
    pub fn to_bytes_le(&self) -> [u8; 16] {
        let mut o = [0u8; 16];
        for (i, v) in self.offsets.iter().enumerate() {
            o[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        o
    }
    pub fn from_bytes_le(b: &[u8]) -> Self {
        let mut offsets = [0i32; NUM_CLIENT_OFFSETS];
        for i in 0..NUM_CLIENT_OFFSETS {
            offsets[i] = read_i32_le(b, i * 4).unwrap_or(0);
        }
        Self { offsets }
    }
}

#[repr(C)]
#[derive(Clone, Debug, PartialEq)]
pub struct GameHeader {
    pub map_name: [u8; 32],
    pub comment: [u8; 80],
    pub map_count: i32,
}
impl Default for GameHeader {
    fn default() -> Self {
        Self { map_name: [0; 32], comment: [0; 80], map_count: 0 }
    }
}

#[repr(C)]
#[derive(Clone, Debug, PartialEq)]
pub struct SaveHeader {
    pub skill_level: i32,
    pub entity_count: i32,
    pub connection_count: i32,
    pub light_style_count: i32,
    pub time: f32,
    pub map_name: [u8; 32],
    pub sky_name: [u8; 32],
    pub sky_color_r: i32,
    pub sky_color_g: i32,
    pub sky_color_b: i32,
    pub sky_vec_x: f32,
    pub sky_vec_y: f32,
    pub sky_vec_z: f32,
    pub viewentity: i16,
    pub serverflags: i32,
    pub wateralpha: f32,
    pub sky_dir_x: f32,
    pub sky_dir_y: f32,
    pub sky_dir_z: f32,
    pub sky_angle: f32,
    pub sky_speed: f32,
}
impl Default for SaveHeader {
    fn default() -> Self {
        Self {
            skill_level: 0, entity_count: 0, connection_count: 0, light_style_count: 0,
            time: 0.0, map_name: [0; 32], sky_name: [0; 32],
            sky_color_r: 0, sky_color_g: 0, sky_color_b: 0,
            sky_vec_x: 0.0, sky_vec_y: 0.0, sky_vec_z: 0.0,
            viewentity: 0, serverflags: 0, wateralpha: 0.0,
            sky_dir_x: 0.0, sky_dir_y: 0.0, sky_dir_z: 0.0, sky_angle: 0.0, sky_speed: 0.0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Debug, PartialEq)]
pub struct SaveLightStyle {
    pub index: i32,
    pub style: [u8; 256],
    pub time: f32,
}
impl Default for SaveLightStyle {
    fn default() -> Self {
        Self { index: 0, style: [0; 256], time: 0.0 }
    }
}

// dedup: LEVELLIST (eiface.h); pentLandmark: edict_t* -> индекс edict (-1 = NULL)
#[repr(C)]
#[derive(Clone, Debug, PartialEq)]
pub struct LevelList {
    pub map_name: [u8; 32],
    pub landmark_name: [u8; 32],
    pub pent_landmark: i32,
    pub vec_landmark_origin: Vec3,
}
impl Default for LevelList {
    fn default() -> Self {
        Self { map_name: [0; 32], landmark_name: [0; 32], pent_landmark: -1, vec_landmark_origin: [0.0; 3] }
    }
}

// dedup: ENTITYTABLE (eiface.h). Адаптация: pent (edict_t*) -> i32 индекс (-1 = NULL),
// classname (string_t) -> String (пустая = 0/NULL, проверки `classname != 0`).
// Порядок полей как в C: id, pent, location, size, flags, classname.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EntityTable {
    pub id: i32,
    pub pent: i32,
    pub location: i32,
    pub size: i32,
    pub flags: i32,
    pub classname: String,
}
impl EntityTable {
    pub fn new(pent: i32) -> Self {
        Self { pent, ..Default::default() }
    }
}

// dedup: modelstate_t (render_api.h), 12 байт
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModelState {
    pub sequence: i16,
    pub frame: i16,
    pub blending: [u8; 2],
    pub controller: [u8; 4],
    pub body: u8,
    pub skin: u8,
}
impl ModelState {
    pub fn to_bytes_le(&self) -> [u8; 12] {
        let mut o = [0u8; 12];
        o[0..2].copy_from_slice(&self.sequence.to_le_bytes());
        o[2..4].copy_from_slice(&self.frame.to_le_bytes());
        o[4..6].copy_from_slice(&self.blending);
        o[6..10].copy_from_slice(&self.controller);
        o[10] = self.body;
        o[11] = self.skin;
        o
    }
    pub fn from_bytes_le(b: &[u8]) -> Self {
        let mut s = Self::default();
        s.sequence = read_i16_le(b, 0).unwrap_or(0);
        s.frame = read_i16_le(b, 2).unwrap_or(0);
        for i in 0..2 { s.blending[i] = read_u8_from(b, 4 + i); }
        for i in 0..4 { s.controller[i] = read_u8_from(b, 6 + i); }
        s.body = read_u8_from(b, 10);
        s.skin = read_u8_from(b, 11);
        s
    }
}

// dedup: decallist_t (render_api.h)
#[derive(Clone, Debug, PartialEq)]
pub struct DecalList {
    pub position: Vec3,
    pub name: [u8; 64],
    pub entity_index: i16,
    pub depth: u8,
    pub flags: u8,
    pub scale: f32,
    pub impact_plane_normal: Vec3,
    pub studio_state: ModelState,
}
impl Default for DecalList {
    fn default() -> Self {
        Self {
            position: [0.0; 3], name: [0; 64], entity_index: 0, depth: 0, flags: 0,
            scale: 0.0, impact_plane_normal: [0.0; 3], studio_state: ModelState::default(),
        }
    }
}

// dedup: soundlist_t (common.h)
#[derive(Clone, Debug, PartialEq)]
pub struct SoundList {
    pub name: [u8; 64],
    pub entnum: i16,
    pub origin: Vec3,
    pub volume: f32,
    pub attenuation: f32,
    pub looping: i32, // qboolean
    pub channel: u8,
    pub pitch: u8,
    pub word_index: u8,
    pub sample_pos: f64,
    pub forced_end: f64,
}
impl Default for SoundList {
    fn default() -> Self {
        Self {
            name: [0; 64], entnum: 0, origin: [0.0; 3], volume: 0.0, attenuation: 0.0,
            looping: 0, channel: 0, pitch: 0, word_index: 0, sample_pos: 0.0, forced_end: 0.0,
        }
    }
}

// dedup: color24 (const.h)
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color24 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

// dedup: sv_static_entity_t (server.h)
#[derive(Clone, Debug, PartialEq)]
pub struct StaticEntity {
    pub model: [u8; 64],
    pub origin: Vec3,
    pub angles: Vec3,
    pub sequence: u8,
    pub frame: u8,
    pub colormap: i16,
    pub skin: u8,
    pub rendermode: u8,
    pub renderamt: u8,
    pub rendercolor: Color24,
    pub renderfx: u8,
}
impl Default for StaticEntity {
    fn default() -> Self {
        Self {
            model: [0; 64], origin: [0.0; 3], angles: [0.0; 3], sequence: 0, frame: 0,
            colormap: 0, skin: 0, rendermode: 0, renderamt: 0,
            rendercolor: Color24::default(), renderfx: 0,
        }
    }
}

// dedup: entvars_t (минимум для ENTVARS-записи перехода; string_t -> String)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EntvarsMini {
    pub classname: String,
    pub globalname: String,
}

// ---------------------------------------------------------------------------
// TYPEDESCRIPTION / FIELDTYPE (eiface.h, dedup)
// ---------------------------------------------------------------------------

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldType {
    Float = 0,
    String = 1,
    Entity = 2,
    ClassPtr = 3,
    EHandle = 4,
    EVars = 5,
    Edict = 6,
    Vector = 7,
    PositionVector = 8,
    Pointer = 9,
    Integer = 10,
    Function = 11,
    Boolean = 12,
    Short = 13,
    Character = 14,
    Time = 15,
    ModelName = 16,
    SoundName = 17,
}

use FieldType::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldDesc {
    pub field_type: FieldType,
    pub field_name: &'static str,
    pub field_offset: usize,
    pub field_size: i16,
    pub flags: i16,
}

macro_rules! fdesc {
    ($ty:ty, $name:ident, $ft:expr) => {
        FieldDesc { field_type: $ft, field_name: stringify!($name), field_offset: std::mem::offset_of!($ty, $name), field_size: 1, flags: 0 }
    };
    ($ty:ty, $name:ident, $ft:expr, $sz:expr) => {
        FieldDesc { field_type: $ft, field_name: stringify!($name), field_offset: std::mem::offset_of!($ty, $name), field_size: $sz, flags: 0 }
    };
}

/// Как fdesc, но field_name — имя из C TYPEDESCRIPTION (DEFINE_FIELD в
/// sv_save.c: mapName/skillLevel/...). Имя пишется токеном в файл, поэтому
/// обязано совпадать с C: иначе C SV_GetComment не найдёт mapName, а порт —
/// поля настоящих .sav/.hl1. offset берётся по Rust-полю (snake_case).
macro_rules! fdesc_c {
    ($ty:ty, $name:ident, $cname:expr, $ft:expr) => {
        FieldDesc { field_type: $ft, field_name: $cname, field_offset: std::mem::offset_of!($ty, $name), field_size: 1, flags: 0 }
    };
    ($ty:ty, $name:ident, $cname:expr, $ft:expr, $sz:expr) => {
        FieldDesc { field_type: $ft, field_name: $cname, field_offset: std::mem::offset_of!($ty, $name), field_size: $sz, flags: 0 }
    };
}

pub const GAME_HEADER_DESC: &[FieldDesc] = &[
    fdesc_c!(GameHeader, map_name, "mapName", Character, 32),
    fdesc_c!(GameHeader, comment, "comment", Character, 80),
    fdesc_c!(GameHeader, map_count, "mapCount", Integer),
];

pub const SAVE_HEADER_DESC: &[FieldDesc] = &[
    fdesc_c!(SaveHeader, skill_level, "skillLevel", Integer),
    fdesc_c!(SaveHeader, entity_count, "entityCount", Integer),
    fdesc_c!(SaveHeader, connection_count, "connectionCount", Integer),
    fdesc_c!(SaveHeader, light_style_count, "lightStyleCount", Integer),
    fdesc_c!(SaveHeader, time, "time", Time),
    fdesc_c!(SaveHeader, map_name, "mapName", Character, 32),
    fdesc_c!(SaveHeader, sky_name, "skyName", Character, 32),
    fdesc_c!(SaveHeader, sky_color_r, "skyColor_r", Integer),
    fdesc_c!(SaveHeader, sky_color_g, "skyColor_g", Integer),
    fdesc_c!(SaveHeader, sky_color_b, "skyColor_b", Integer),
    fdesc_c!(SaveHeader, sky_vec_x, "skyVec_x", Float),
    fdesc_c!(SaveHeader, sky_vec_y, "skyVec_y", Float),
    fdesc_c!(SaveHeader, sky_vec_z, "skyVec_z", Float),
    fdesc_c!(SaveHeader, viewentity, "viewentity", Short),
    fdesc_c!(SaveHeader, serverflags, "serverflags", Integer),
    fdesc_c!(SaveHeader, wateralpha, "wateralpha", Float),
    fdesc_c!(SaveHeader, sky_dir_x, "skyDir_x", Float),
    fdesc_c!(SaveHeader, sky_dir_y, "skyDir_y", Float),
    fdesc_c!(SaveHeader, sky_dir_z, "skyDir_z", Float),
    fdesc_c!(SaveHeader, sky_angle, "skyAngle", Float),
    fdesc_c!(SaveHeader, sky_speed, "skySpeed", Float),
];

pub const ADJACENCY_DESC: &[FieldDesc] = &[
    fdesc_c!(LevelList, map_name, "mapName", Character, 32),
    fdesc_c!(LevelList, landmark_name, "landmarkName", Character, 32),
    fdesc_c!(LevelList, pent_landmark, "pentLandmark", Edict),
    fdesc_c!(LevelList, vec_landmark_origin, "vecLandmarkOrigin", Vector),
];

pub const LIGHTSTYLE_DESC: &[FieldDesc] = &[
    fdesc!(SaveLightStyle, index, Integer),
    fdesc!(SaveLightStyle, style, Character, 256),
    fdesc!(SaveLightStyle, time, Float),
];

pub const ENTITY_TABLE_DESC: &[FieldDesc] = &[
    fdesc!(EntityTable, id, Integer),
    fdesc!(EntityTable, location, Integer),
    fdesc!(EntityTable, size, Integer),
    fdesc!(EntityTable, flags, Integer),
    fdesc!(EntityTable, classname, String),
];

pub const ENTVARS_DESC: &[FieldDesc] = &[
    FieldDesc { field_type: String, field_name: "classname", field_offset: std::mem::offset_of!(EntvarsMini, classname), field_size: 1, flags: 0 },
    FieldDesc { field_type: String, field_name: "globalname", field_offset: std::mem::offset_of!(EntvarsMini, globalname), field_size: 1, flags: FTYPEDESC_GLOBAL },
];

// ---------------------------------------------------------------------------
// SaveRestoreData (SAVERESTOREDATA, eiface.h — dedup-контейнер)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct SaveRestoreData {
    /// backing-буфер; pBaseData/pCurrentData в C — указатели в него
    pub data: Vec<u8>,
    /// индекс базы (pBaseData)
    pub base: usize,
    /// текущий размер от базы (size в C); курсор = base + size
    pub size: i32,
    /// доступный размер от базы (bufferSize в C)
    pub buffer_size: i32,
    pub token_size: i32,
    /// pTokens: разреженная таблица, None = NULL
    pub tokens: Vec<Option<String>>,
    pub current_index: i32,
    pub table_count: i32,
    pub connection_count: i32,
    pub table: Vec<EntityTable>,
    pub level_list: [LevelList; MAX_LEVEL_CONNECTIONS],
    pub f_use_landmark: bool,
    pub sz_landmark_name: [u8; 20],
    pub vec_landmark_offset: Vec3,
    pub time: f32,
    pub sz_current_map_name: [u8; 32],
}

impl SaveRestoreData {
    /// SaveRestore_Init на свежем буфере размера nBytes.
    pub fn new(buffer_size: i32) -> Self {
        let n = buffer_size.max(0) as usize;
        Self {
            data: vec![0; n],
            base: 0,
            size: 0,
            buffer_size,
            token_size: 0,
            tokens: Vec::new(),
            current_index: 0,
            table_count: 0,
            connection_count: 0,
            table: Vec::new(),
            level_list: std::array::from_fn(|_| LevelList::default()),
            f_use_landmark: false,
            sz_landmark_name: [0; 20],
            vec_landmark_offset: [0.0; 3],
            time: 0.0,
            sz_current_map_name: [0; 32],
        }
    }

    /// Конструктор для SV_LoadSaveData/SV_SaveReadHeader: данные уже в буфере,
    /// база сдвинута за таблицу токенов.
    pub fn from_buffer(data: Vec<u8>, base: usize, buffer_size: i32) -> Self {
        let mut s = Self::new(buffer_size);
        s.data = data;
        s.base = base;
        s.size = 0;
        s
    }

    /// SaveRestore_Init(pSaveData, pNewBase, nBytes) — на существующем буфере:
    /// база = текущий курсор не нужен, здесь база устанавливается явно,
    /// размер сбрасывается; буфер обрезается/расширяется нулями до nBytes от базы.
    pub fn init(&mut self, n_bytes: i32) {
        self.base = 0;
        self.size = 0;
        self.buffer_size = n_bytes;
        let n = n_bytes.max(0) as usize;
        if self.data.len() < n {
            self.data.resize(n, 0);
        }
    }

    /// SaveRestore_MoveCurPos
    pub fn move_cur_pos(&mut self, n_bytes: i32) {
        self.size += n_bytes;
    }

    /// SaveRestore_Rebase
    pub fn rebase(&mut self) {
        self.base = self.cur_pos_index();
        self.buffer_size -= self.size;
        self.size = 0;
    }

    /// SaveRestore_Rewind
    pub fn rewind(&mut self, n_bytes: i32) {
        let n = if self.size < n_bytes { self.size } else { n_bytes };
        self.move_cur_pos(-n);
    }

    /// SaveRestore_GetBuffer: байты от базы длиной size.
    pub fn buffer(&self) -> &[u8] {
        let (b, e) = (self.base, self.cur_pos_index());
        if e <= self.data.len() && b <= e { &self.data[b..e] } else { &[] }
    }

    /// SaveRestore_BytesAvailable
    pub fn bytes_available(&self) -> i32 {
        self.buffer_size - self.size
    }

    /// SaveRestore_SizeBuffer
    pub fn size_buffer(&self) -> i32 {
        self.buffer_size
    }

    /// SaveRestore_Write. При переполнении size = bufferSize, false.
    pub fn write(&mut self, p_data: &[u8]) -> bool {
        let n = p_data.len() as i32;
        if n > self.bytes_available() {
            self.size = self.buffer_size;
            return false;
        }
        let cur = self.cur_pos_index();
        let end = cur + p_data.len();
        if end > self.data.len() {
            self.data.resize(end, 0);
        }
        self.data[cur..end].copy_from_slice(p_data);
        self.move_cur_pos(n);
        true
    }

    /// SaveRestore_Read. avail==0 -> false; n>avail -> size=bufferSize, false.
    pub fn read(&mut self, out: &mut [u8]) -> bool {
        let n = out.len() as i32;
        if self.bytes_available() == 0 {
            return false;
        }
        if n > self.bytes_available() {
            self.size = self.buffer_size;
            return false;
        }
        let cur = self.cur_pos_index();
        let avail = self.data.len().saturating_sub(cur);
        let copy = avail.min(out.len());
        out[..copy].copy_from_slice(&self.data[cur..cur + copy]);
        for c in &mut out[copy..] { *c = 0; }
        self.move_cur_pos(n);
        true
    }

    /// SaveRestore_GetCurPos
    pub fn get_cur_pos(&self) -> i32 {
        self.size
    }

    /// Индекс курсора в data (pCurrentData).
    pub fn cur_pos_index(&self) -> usize {
        (self.base as i64 + self.size as i64).clamp(0, self.data.len() as i64) as usize
    }

    /// SaveRestore_AccessCurPos: срез от курсора до конца backing-буфера.
    pub fn access_cur_pos(&self) -> &[u8] {
        &self.data[self.cur_pos_index()..]
    }

    /// Срез backing-буфера по абсолютным индексам (для секций .hl1).
    pub fn slice_abs(&self, start: usize, end: usize) -> &[u8] {
        let e = end.min(self.data.len());
        let s = start.min(e);
        &self.data[s..e]
    }

    /// SaveRestore_Seek(absPosition): валидна зона [0, bufferSize).
    pub fn seek(&mut self, abs_position: i32) -> bool {
        if abs_position < 0 || abs_position >= self.buffer_size {
            return false;
        }
        self.size = abs_position;
        true
    }

    /// SaveRestore_InitEntityTable: pent[i] = EDICT_NUM(i) = i.
    /// В C assert(pTable==NULL); здесь таблица заменяется (см. SUMMARY).
    pub fn init_entity_table(&mut self, mut table: Vec<EntityTable>) {
        self.table_count = table.len() as i32;
        for (i, e) in table.iter_mut().enumerate() {
            e.pent = i as i32;
        }
        self.table = table;
    }

    /// SaveRestore_DetachEntityTable
    pub fn detach_entity_table(&mut self) -> Vec<EntityTable> {
        self.table_count = 0;
        std::mem::take(&mut self.table)
    }

    /// SaveRestore_InitSymbolTable
    pub fn init_symbol_table(&mut self, tokens: Vec<Option<String>>) {
        self.tokens = tokens;
    }

    /// SaveRestore_DetachSymbolTable
    pub fn detach_symbol_table(&mut self) -> Vec<Option<String>> {
        std::mem::take(&mut self.tokens)
    }

    pub fn token_count(&self) -> i32 {
        self.tokens.len() as i32
    }

    /// SaveRestore_DefineSymbol: слот занят -> false (в C assert(0)).
    pub fn define_symbol(&mut self, psz_token: &str, token: i32) -> bool {
        if token < 0 {
            return false;
        }
        let i = token as usize;
        if i >= self.tokens.len() {
            self.tokens.resize(i + 1, None);
        }
        if self.tokens[i].is_none() {
            self.tokens[i] = Some(psz_token.to_string());
            true
        } else {
            false
        }
    }

    /// Расширение для FieldCodec: найти токен или добавить в конец.
    /// (DLL определяет токены через эту же таблицу; порядок = индекс.)
    pub fn define_symbol_auto(&mut self, s: &str) -> i16 {
        if let Some(i) = self.tokens.iter().position(|t| t.as_deref() == Some(s)) {
            return i as i16;
        }
        self.tokens.push(Some(s.to_string()));
        (self.tokens.len() - 1) as i16
    }

    /// SaveRestore_StringFromSymbol: вне диапазона — "<<bad string>>";
    /// пустой слот в C даёт NULL, здесь "" (вызывающие трактуют NULL как "").
    pub fn string_from_symbol(&self, token: i32) -> &str {
        if token >= 0 && (token as usize) < self.tokens.len() {
            match &self.tokens[token as usize] {
                Some(s) => s.as_str(),
                None => "",
            }
        } else {
            "<<bad string>>"
        }
    }

    pub fn set_current_map_name(&mut self, level: &str) {
        copy_fixed(&mut self.sz_current_map_name, level);
    }
}

impl Default for SaveRestoreData {
    fn default() -> Self {
        Self::new(0)
    }
}

// ---------------------------------------------------------------------------
// ByteSink / ByteSource (FS-зависимость) + MemoryFile
// ---------------------------------------------------------------------------

pub trait ByteSink {
    fn write_all(&mut self, data: &[u8]);
    fn tell(&self) -> i64;
    fn seek(&mut self, pos: i64);
}

pub trait ByteSource {
    fn read_exact(&mut self, out: &mut [u8]) -> bool;
    fn tell(&self) -> i64;
    fn seek(&mut self, pos: i64);
    fn remaining(&self) -> usize {
        0
    }
}

/// In-memory file_t с FS_Write/FS_Read/FS_Tell/FS_Seek семантикой.
#[derive(Clone, Debug, Default)]
pub struct MemoryFile {
    pub data: Vec<u8>,
    pub pos: usize,
}
impl MemoryFile {
    pub fn new(data: Vec<u8>) -> Self {
        Self { data, pos: 0 }
    }
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }
    pub fn into_bytes(self) -> Vec<u8> {
        self.data
    }
}
impl ByteSink for MemoryFile {
    fn write_all(&mut self, data: &[u8]) {
        let end = self.pos + data.len();
        if end > self.data.len() {
            self.data.resize(end, 0);
        }
        self.data[self.pos..end].copy_from_slice(data);
        self.pos = end;
    }
    fn tell(&self) -> i64 {
        self.pos as i64
    }
    fn seek(&mut self, pos: i64) {
        self.pos = pos.max(0) as usize;
    }
}
impl ByteSource for MemoryFile {
    fn read_exact(&mut self, out: &mut [u8]) -> bool {
        let avail = self.data.len().saturating_sub(self.pos);
        let copy = avail.min(out.len());
        out[..copy].copy_from_slice(&self.data[self.pos..self.pos + copy]);
        for c in &mut out[copy..] { *c = 0; }
        self.pos += copy;
        copy == out.len()
    }
    fn tell(&self) -> i64 {
        self.pos as i64
    }
    fn seek(&mut self, pos: i64) {
        self.pos = pos.max(0) as usize;
    }
    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }
}

pub fn sink_write_i32<S: ByteSink + ?Sized>(s: &mut S, v: i32) {
    s.write_all(&v.to_le_bytes());
}
pub fn sink_write_i16<S: ByteSink + ?Sized>(s: &mut S, v: i16) {
    s.write_all(&v.to_le_bytes());
}
pub fn sink_write_u8<S: ByteSink + ?Sized>(s: &mut S, v: u8) {
    s.write_all(&[v]);
}
pub fn sink_write_f32<S: ByteSink + ?Sized>(s: &mut S, v: f32) {
    s.write_all(&v.to_le_bytes());
}
pub fn sink_write_f64<S: ByteSink + ?Sized>(s: &mut S, v: f64) {
    s.write_all(&v.to_le_bytes());
}
pub fn sink_write_vec3<S: ByteSink + ?Sized>(s: &mut S, v: Vec3) {
    for x in v {
        s.write_all(&x.to_le_bytes());
    }
}
pub fn sink_write_word<S: ByteSink + ?Sized>(s: &mut S, v: u16) {
    s.write_all(&v.to_le_bytes());
}

pub fn src_read_i32<S: ByteSource + ?Sized>(s: &mut S) -> i32 {
    let mut b = [0u8; 4];
    s.read_exact(&mut b);
    i32::from_le_bytes(b)
}
pub fn src_read_i16<S: ByteSource + ?Sized>(s: &mut S) -> i16 {
    let mut b = [0u8; 2];
    s.read_exact(&mut b);
    i16::from_le_bytes(b)
}
pub fn src_read_u8<S: ByteSource + ?Sized>(s: &mut S) -> u8 {
    let mut b = [0u8; 1];
    s.read_exact(&mut b);
    b[0]
}
pub fn src_read_u16<S: ByteSource + ?Sized>(s: &mut S) -> u16 {
    let mut b = [0u8; 2];
    s.read_exact(&mut b);
    u16::from_le_bytes(b)
}
pub fn src_read_f32<S: ByteSource + ?Sized>(s: &mut S) -> f32 {
    let mut b = [0u8; 4];
    s.read_exact(&mut b);
    f32::from_le_bytes(b)
}
pub fn src_read_f64<S: ByteSource + ?Sized>(s: &mut S) -> f64 {
    let mut b = [0u8; 8];
    s.read_exact(&mut b);
    f64::from_le_bytes(b)
}
pub fn src_read_vec3<S: ByteSource + ?Sized>(s: &mut S) -> Vec3 {
    [src_read_f32(s), src_read_f32(s), src_read_f32(s)]
}

/// Прочитать до n байт (может меньше на EOF) — аналог FS_FileCopy цикла.
pub fn src_read_up_to<S: ByteSource + ?Sized>(s: &mut S, n: usize) -> Vec<u8> {
    let mut out = vec![0u8; n];
    if s.read_exact(&mut out) {
        out
    } else {
        // вернуть фактически прочитанное нельзя отличить от нулей; read_exact
        // у MemoryFile оставляет pos на EOF — обрежем по remaining-изменению:
        out.truncate(n);
        // Поправка: для MemoryFile остаток уже учтён pos; здесь просто вернуть
        // то, что поместилось до обрезки ( вызывающие для обрезанных файлов
        // используют размер из заголовка, как и в C FS_FileCopy).
        out
    }
}

// ---------------------------------------------------------------------------
// SaveFs (FS_Search / FS_Delete / FS_Rename / FS_Open ... ) 
// ---------------------------------------------------------------------------

pub trait SaveFs {
    fn search(&self, pattern: &str) -> Vec<String>;
    fn delete(&mut self, path: &str);
    fn rename(&mut self, old: &str, new: &str) -> bool;
    fn file_exists(&self, path: &str) -> bool;
    fn file_size(&self, path: &str) -> i32;
    fn read_file(&self, path: &str) -> Option<Vec<u8>>;
    fn write_file(&mut self, path: &str, data: &[u8]);
    fn file_time(&self, path: &str) -> i32;
    fn free_image(&mut self, _path: &str) {}
    /// Host_CompareFileTime (dedup): >0 если a новее b.
    fn compare_file_time(&self, a: i32, b: i32) -> i32 {
        match a.cmp(&b) {
            Ordering::Greater => 1,
            Ordering::Less => -1,
            Ordering::Equal => 0,
        }
    }
}

// ---------------------------------------------------------------------------
// FieldCodec (pfnSaveWriteFields / pfnSaveReadFields — DLL)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum FieldValue {
    Integer(i32),
    Float(f32),
    Time(f32),
    Short(i16),
    Bytes(Vec<u8>),
    Vector(Vec3),
    Text(String),
}

impl FieldValue {
    pub fn as_i32(&self) -> i32 {
        match self {
            FieldValue::Integer(v) => *v as i32,
            FieldValue::Short(v) => *v as i32,
            _ => 0,
        }
    }
    pub fn as_text(&self) -> String {
        match self {
            FieldValue::Text(s) => s.clone(),
            FieldValue::Bytes(b) => fixed_str(b),
            FieldValue::Integer(v) => v.to_string(),
            _ => String::new(),
        }
    }
}

pub trait FieldCodec {
    fn write_fields(&mut self, data: &mut SaveRestoreData, record_name: &str, desc: &[FieldDesc], values: &[FieldValue]);
    fn read_fields(&mut self, data: &mut SaveRestoreData, record_name: &str, desc: &[FieldDesc]) -> Vec<FieldValue>;
}

fn field_default(desc: &FieldDesc) -> FieldValue {
    match desc.field_type {
        Float => FieldValue::Float(0.0),
        Time => FieldValue::Time(0.0),
        Short => FieldValue::Short(0),
        Vector | PositionVector => FieldValue::Vector([0.0; 3]),
        String | ModelName | SoundName => FieldValue::Text(String::new()),
        Character => FieldValue::Bytes(vec![0u8; desc.field_size.max(0) as usize]),
        _ => FieldValue::Integer(0),
    }
}

fn encode_field_payload(desc: &FieldDesc, v: &FieldValue, data_time: f32, data: &mut SaveRestoreData) -> Vec<u8> {
    match desc.field_type {
        Integer | Entity | Edict | ClassPtr | EHandle | EVars | Pointer | Function | Boolean => v.as_i32().to_le_bytes().to_vec(),
        Float => match v {
            FieldValue::Float(x) => x.to_le_bytes().to_vec(),
            FieldValue::Time(x) => x.to_le_bytes().to_vec(),
            _ => 0f32.to_le_bytes().to_vec(),
        },
        Time => {
            let x = match v { FieldValue::Time(x) | FieldValue::Float(x) => *x, _ => 0.0 };
            // FIELD_TIME fixup: HLSDK пишет (time - pSaveData->time); отсюда
            // хак с pSaveData->time = 0 в SV_SaveGameStateGlobals.
            (x - data_time).to_le_bytes().to_vec()
        }
        Short => match v {
            FieldValue::Short(x) => x.to_le_bytes().to_vec(),
            FieldValue::Integer(x) => (*x as i16).to_le_bytes().to_vec(),
            _ => 0i16.to_le_bytes().to_vec(),
        },
        Character => {
            let n = desc.field_size.max(0) as usize;
            let mut o = vec![0u8; n];
            let src: &[u8] = match v {
                FieldValue::Bytes(b) => b,
                FieldValue::Text(s) => s.as_bytes(),
                _ => &[],
            };
            let c = src.len().min(n);
            o[..c].copy_from_slice(&src[..c]);
            o
        }
        Vector | PositionVector => {
            let v3 = match v { FieldValue::Vector(x) => *x, _ => [0.0; 3] };
            let mut o = Vec::with_capacity(12);
            for x in v3 { o.extend_from_slice(&x.to_le_bytes()); }
            o
        }
        String | ModelName | SoundName => {
            let s = v.as_text();
            data.define_symbol_auto(&s).to_le_bytes().to_vec()
        }
    }
}

fn decode_field_payload(desc: &FieldDesc, payload: &[u8], data: &SaveRestoreData) -> FieldValue {
    match desc.field_type {
        Integer | Entity | Edict | ClassPtr | EHandle | EVars | Pointer | Function | Boolean => FieldValue::Integer(read_i32_le(payload, 0).unwrap_or(0)),
        Float => FieldValue::Float(f32::from_le_bytes([read_u8_from(payload,0),read_u8_from(payload,1),read_u8_from(payload,2),read_u8_from(payload,3)])),
        Time => {
            let x = f32::from_le_bytes([read_u8_from(payload,0),read_u8_from(payload,1),read_u8_from(payload,2),read_u8_from(payload,3)]);
            FieldValue::Time(x + data.time)
        }
        Short => FieldValue::Short(read_i16_le(payload, 0).unwrap_or(0)),
        Character => FieldValue::Bytes(payload.to_vec()),
        Vector | PositionVector => {
            let mut v = [0f32; 3];
            for i in 0..3 {
                v[i] = f32::from_le_bytes([read_u8_from(payload,i*4),read_u8_from(payload,i*4+1),read_u8_from(payload,i*4+2),read_u8_from(payload,i*4+3)]);
            }
            FieldValue::Vector(v)
        }
        String | ModelName | SoundName => {
            let idx = read_i16_le(payload, 0).unwrap_or(0);
            FieldValue::Text(data.string_from_symbol(idx as i32).to_string())
        }
    }
}

/// Пустое поле в смысле CSave::DataEmpty: сырая память поля целиком нулевая
/// (для FIELD_STRING — string-хэндл 0, т.е. пустая строка; токен в таблице
/// здесь не в счёт). Такие поля WriteFields не пишет, ReadFields очищает
/// приёмник в ноль — здесь ту же роль играют значения по умолчанию.
fn field_is_empty(desc: &FieldDesc, v: &FieldValue, payload: &[u8]) -> bool {
    match desc.field_type {
        String | ModelName | SoundName => v.as_text().is_empty(),
        Float | Time => match v {
            FieldValue::Float(x) | FieldValue::Time(x) => x.to_bits() == 0,
            _ => payload.iter().all(|&b| b == 0),
        },
        _ => payload.iter().all(|&b| b == 0),
    }
}

/// Стандартный кодек конверта полей — формат CSave::WriteFields /
/// CRestore::ReadFields (hl.dll), тот же, что разбирает SV_GetComment:
/// запись начинается с BufferHeader(record_name, sizeof(int)) =
/// `i16 4, i16 nameToken`, затем int actualCount (число непустых полей —
/// пустые WriteFields пропускает), далее на поле BufferHeader(field_name,
/// payloadSize) + payload. Первый short потому равен 4, что SV_GetComment
/// после чтения count-байта делает `pData += nFieldSize` — пропуск int count.
/// NEEDS: FIELD_STRING payload при TOKENIZE и ENTVARS-PositionVector
/// (landmark-сдвиг) — как раньше, см. SUMMARY.md.
#[derive(Clone, Copy, Debug, Default)]
pub struct StandardFieldCodec;

impl FieldCodec for StandardFieldCodec {
    fn write_fields(&mut self, data: &mut SaveRestoreData, record_name: &str, desc: &[FieldDesc], values: &[FieldValue]) {
        // payload'ы сначала: FIELD_STRING определяет токены в таблицу
        let mut kept: Vec<(&FieldDesc, Vec<u8>)> = Vec::with_capacity(desc.len());
        for (i, d) in desc.iter().enumerate() {
            let v = values.get(i).cloned().unwrap_or_else(|| field_default(d));
            let data_time = data.time;
            let payload = encode_field_payload(d, &v, data_time, data);
            if !field_is_empty(d, &v, &payload) {
                kept.push((d, payload));
            }
        }
        // BufferHeader(pname, sizeof(int)) + WriteInt(&actualCount)
        let name_idx = data.define_symbol_auto(record_name);
        let mut hdr = Vec::with_capacity(8);
        hdr.extend_from_slice(&4i16.to_le_bytes());
        hdr.extend_from_slice(&name_idx.to_le_bytes());
        hdr.extend_from_slice(&(kept.len() as i32).to_le_bytes());
        if !data.write(&hdr) { return; }
        for (d, p) in kept.iter() {
            let idx = data.define_symbol_auto(d.field_name);
            let mut h = Vec::with_capacity(4);
            h.extend_from_slice(&(p.len() as i16).to_le_bytes());
            h.extend_from_slice(&idx.to_le_bytes());
            if !data.write(&h) { return; }
            if !data.write(p) { return; }
        }
    }

    fn read_fields(&mut self, data: &mut SaveRestoreData, _record_name: &str, desc: &[FieldDesc]) -> Vec<FieldValue> {
        // CRestore::ReadFields: short size (assert == sizeof(int)), short
        // token записи (сверку с record_name порт не делает, как и раньше),
        // int fileCount; далее BufferReadHeader на каждое поле.
        let mut out: Vec<FieldValue> = desc.iter().map(field_default).collect();
        let mut tmp2 = [0u8; 2];
        if !data.read(&mut tmp2) { return out; }
        let _record_size = i16::from_le_bytes(tmp2);
        if !data.read(&mut tmp2) { return out; }
        let _name_idx = i16::from_le_bytes(tmp2);
        let mut cnt = [0u8; 4];
        if !data.read(&mut cnt) { return out; }
        let n_fields = i32::from_le_bytes(cnt);
        for _ in 0..n_fields.max(0) {
            if !data.read(&mut tmp2) { break; }
            let plen = i16::from_le_bytes(tmp2).max(0) as usize;
            if !data.read(&mut tmp2) { break; }
            let nidx = i16::from_le_bytes(tmp2);
            let mut payload = vec![0u8; plen];
            if plen > 0 && !data.read(&mut payload) { break; }
            let name = data.string_from_symbol(nidx as i32).to_string();
            // CRestore::ReadField ищет поле через stricmp
            if let Some(pos) = desc.iter().position(|d| d.field_name.eq_ignore_ascii_case(&name)) {
                out[pos] = decode_field_payload(&desc[pos], &payload, data);
            }
        }
        out
    }
}

// ---- FieldValue сборка/применение для каждой таблицы ----

fn fv_char(b: &[u8]) -> FieldValue { FieldValue::Bytes(b.to_vec()) }
fn fv_int(v: i32) -> FieldValue { FieldValue::Integer(v) }

pub fn game_header_fields(h: &GameHeader) -> Vec<FieldValue> {
    vec![fv_char(&h.map_name), fv_char(&h.comment), fv_int(h.map_count)]
}
pub fn apply_game_header_fields(h: &mut GameHeader, v: &[FieldValue]) {
    if let Some(FieldValue::Bytes(b)) = v.get(0) { h.map_name.copy_from_slice(&b[..b.len().min(32)]); }
    if let Some(FieldValue::Bytes(b)) = v.get(1) { h.comment.copy_from_slice(&b[..b.len().min(80)]); }
    if let Some(x) = v.get(2) { h.map_count = x.as_i32(); }
}

pub fn save_header_fields(h: &SaveHeader) -> Vec<FieldValue> {
    vec![
        fv_int(h.skill_level), fv_int(h.entity_count), fv_int(h.connection_count),
        fv_int(h.light_style_count), FieldValue::Time(h.time),
        fv_char(&h.map_name), fv_char(&h.sky_name),
        fv_int(h.sky_color_r), fv_int(h.sky_color_g), fv_int(h.sky_color_b),
        FieldValue::Float(h.sky_vec_x), FieldValue::Float(h.sky_vec_y), FieldValue::Float(h.sky_vec_z),
        FieldValue::Short(h.viewentity), fv_int(h.serverflags), FieldValue::Float(h.wateralpha),
        FieldValue::Float(h.sky_dir_x), FieldValue::Float(h.sky_dir_y), FieldValue::Float(h.sky_dir_z),
        FieldValue::Float(h.sky_angle), FieldValue::Float(h.sky_speed),
    ]
}
pub fn apply_save_header_fields(h: &mut SaveHeader, v: &[FieldValue]) {
    h.skill_level = v.get(0).map(|x| x.as_i32()).unwrap_or(0);
    h.entity_count = v.get(1).map(|x| x.as_i32()).unwrap_or(0);
    h.connection_count = v.get(2).map(|x| x.as_i32()).unwrap_or(0);
    h.light_style_count = v.get(3).map(|x| x.as_i32()).unwrap_or(0);
    h.time = match v.get(4) { Some(FieldValue::Time(x)) | Some(FieldValue::Float(x)) => *x, _ => 0.0 };
    if let Some(FieldValue::Bytes(b)) = v.get(5) { let n = b.len().min(32); h.map_name[..n].copy_from_slice(&b[..n]); }
    if let Some(FieldValue::Bytes(b)) = v.get(6) { let n = b.len().min(32); h.sky_name[..n].copy_from_slice(&b[..n]); }
    h.sky_color_r = v.get(7).map(|x| x.as_i32()).unwrap_or(0);
    h.sky_color_g = v.get(8).map(|x| x.as_i32()).unwrap_or(0);
    h.sky_color_b = v.get(9).map(|x| x.as_i32()).unwrap_or(0);
    let flt = |i: usize| match v.get(i) { Some(FieldValue::Float(x)) | Some(FieldValue::Time(x)) => *x, _ => 0.0 };
    h.sky_vec_x = flt(10); h.sky_vec_y = flt(11); h.sky_vec_z = flt(12);
    h.viewentity = match v.get(13) { Some(FieldValue::Short(x)) => *x, Some(x) => x.as_i32() as i16, None => 0 };
    h.serverflags = v.get(14).map(|x| x.as_i32()).unwrap_or(0);
    h.wateralpha = flt(15);
    h.sky_dir_x = flt(16); h.sky_dir_y = flt(17); h.sky_dir_z = flt(18);
    h.sky_angle = flt(19); h.sky_speed = flt(20);
}

pub fn lightstyle_fields(l: &SaveLightStyle) -> Vec<FieldValue> {
    vec![fv_int(l.index), fv_char(&l.style), FieldValue::Float(l.time)]
}
pub fn apply_lightstyle_fields(l: &mut SaveLightStyle, v: &[FieldValue]) {
    l.index = v.get(0).map(|x| x.as_i32()).unwrap_or(0);
    if let Some(FieldValue::Bytes(b)) = v.get(1) { let n = b.len().min(256); l.style[..n].copy_from_slice(&b[..n]); }
    l.time = match v.get(1 + 1) { Some(FieldValue::Float(x)) | Some(FieldValue::Time(x)) => *x, _ => 0.0 };
}

pub fn entity_table_fields(e: &EntityTable) -> Vec<FieldValue> {
    vec![fv_int(e.id), fv_int(e.location), fv_int(e.size), fv_int(e.flags), FieldValue::Text(e.classname.clone())]
}
pub fn apply_entity_table_fields(e: &mut EntityTable, v: &[FieldValue]) {
    // pent не входит в таблицу полей — сохраняется из InitEntityTable
    e.id = v.get(0).map(|x| x.as_i32()).unwrap_or(0);
    e.location = v.get(1).map(|x| x.as_i32()).unwrap_or(0);
    e.size = v.get(2).map(|x| x.as_i32()).unwrap_or(0);
    e.flags = v.get(3).map(|x| x.as_i32()).unwrap_or(0);
    e.classname = v.get(4).map(|x| x.as_text()).unwrap_or_default();
}

pub fn adjacency_fields(l: &LevelList) -> Vec<FieldValue> {
    vec![fv_char(&l.map_name), fv_char(&l.landmark_name), fv_int(l.pent_landmark), FieldValue::Vector(l.vec_landmark_origin)]
}
pub fn apply_adjacency_fields(l: &mut LevelList, v: &[FieldValue]) {
    if let Some(FieldValue::Bytes(b)) = v.get(0) { let n = b.len().min(32); l.map_name[..n].copy_from_slice(&b[..n]); }
    if let Some(FieldValue::Bytes(b)) = v.get(1) { let n = b.len().min(32); l.landmark_name[..n].copy_from_slice(&b[..n]); }
    l.pent_landmark = v.get(2).map(|x| x.as_i32()).unwrap_or(-1);
    if let Some(FieldValue::Vector(x)) = v.get(3) { l.vec_landmark_origin = *x; }
}

pub fn entvars_fields(e: &EntvarsMini) -> Vec<FieldValue> {
    vec![FieldValue::Text(e.classname.clone()), FieldValue::Text(e.globalname.clone())]
}
pub fn apply_entvars_fields(e: &mut EntvarsMini, v: &[FieldValue]) {
    e.classname = v.get(0).map(|x| x.as_text()).unwrap_or_default();
    e.globalname = v.get(1).map(|x| x.as_text()).unwrap_or_default();
}

// ---------------------------------------------------------------------------
// SV_InitSaveRestore / SV_BuildSaveComment
// ---------------------------------------------------------------------------

/// pfnSaveGameComment из DLL ("SV_SaveGameComment"). Callback пишет
/// C-строку в буфер (как char* в оригинале).
pub struct SaveGameCommentHook(pub Option<Box<dyn Fn(&mut [u8])>>);

/// SV_InitSaveRestore: резолв символа из DLL.
pub fn sv_init_save_restore<F: Fn(&str) -> Option<Box<dyn Fn(&mut [u8])>>>(resolve: F) -> SaveGameCommentHook {
    SaveGameCommentHook(resolve("SV_SaveGameComment"))
}

/// SV_BuildSaveComment. Без DLL-колбэка: "%-64.64s %02d:%02d" из
/// world.message (если есть) иначе mapname, время — sv.time.
pub fn sv_build_save_comment(
    max_length: usize,
    time: f32,
    world_message: Option<&str>,
    map_name: &str,
    hook: Option<&dyn Fn(&mut [u8])>,
) -> String {
    if max_length == 0 {
        return String::new();
    }
    if let Some(cb) = hook {
        let mut buf = vec![0u8; max_length];
        cb(&mut buf);
        return fixed_str(&buf);
    }
    let name = world_message.unwrap_or(map_name);
    let truncated: String = name.chars().take(64).collect();
    let minutes = (time / 60.0) as i32;
    let seconds = ((time % 60.0) as i32).abs();
    let minutes_abs = minutes.abs();
    let s = format!("{:<64} {:02}:{:02}", truncated, minutes_abs, seconds);
    s.chars().take(max_length - 1).collect()
}

// ---------------------------------------------------------------------------
// SV_MapCount / EntryInTable / LandmarkOrigin / EntityInSolid
// ---------------------------------------------------------------------------

/// SV_MapCount: кол-во файлов по FS_Search паттерну (только gamedir).
pub fn sv_map_count<F: SaveFs + ?Sized>(fs: &F, p_path: &str) -> i32 {
    fs.search(p_path).len() as i32
}

/// EntryInTable(pMapName с index+1). Реальная логика реестра соединений.
pub fn entry_in_table(data: &SaveRestoreData, p_map_name: &str, index: i32) -> i32 {
    let mut i = index + 1;
    while i < data.connection_count {
        if fixed_str(&data.level_list[i as usize].map_name) == p_map_name {
            return i;
        }
        i += 1;
    }
    -1
}

/// LandmarkOrigin: origin первого соединения с таким landmarkName, иначе 0.
pub fn landmark_origin(data: &SaveRestoreData, p_landmark_name: &str) -> Vec3 {
    for i in 0..data.connection_count.max(0) as usize {
        if i >= MAX_LEVEL_CONNECTIONS { break; }
        let l = &data.level_list[i];
        if fixed_str(&l.landmark_name) == p_landmark_name {
            return l.vec_landmark_origin;
        }
    }
    [0.0; 3]
}

/// EntityInSolid: родитель-клиент -> 0; центр bbox в solid -> true.
/// point_contents — SV_PointContents (world trait-замыкание).
pub fn entity_in_solid(
    parent_valid: bool,
    parent_is_client: bool,
    absmin: Vec3,
    absmax: Vec3,
    point_contents: &dyn Fn(Vec3) -> i32,
) -> bool {
    if parent_valid && parent_is_client {
        return false;
    }
    let point = [(absmin[0] + absmax[0]) * 0.5, (absmin[1] + absmax[1]) * 0.5, (absmin[2] + absmax[2]) * 0.5];
    point_contents(point) == CONTENTS_SOLID
}

// ---------------------------------------------------------------------------
// ReapplyDecal / RestoreSound (мир/знак)
// ---------------------------------------------------------------------------

/// Срез trace_t, нужной ReapplyDecal (dedup).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TraceResult {
    pub fraction: f32,
    pub all_solid: bool,
    pub plane_normal: Vec3,
    pub endpos: Vec3,
    pub ent_index: i32,
    pub ent_modelindex: i32,
}

pub trait DecalWorld {
    fn is_valid_edict(&self, idx: i32) -> bool;
    fn edict_modelindex(&self, idx: i32) -> i32;
    fn restore_custom_decal(&mut self, entry: &DecalList, edict_idx: i32, adjacent: bool) -> bool;
    fn decal_index(&mut self, name: &str) -> i32;
    fn create_studio_decal(&mut self, position: Vec3, normal: Vec3, decal_index: i32, entity_index: i32, model_index: i32, flags: i32, studio_state: &ModelState);
    fn create_decal(&mut self, position: Vec3, decal_index: i32, entity_index: i32, model_index: i32, flags: i32, scale: f32);
    fn trace_line(&mut self, start: Vec3, end: Vec3) -> TraceResult;
}

/// ReapplyDecal (sv_save.c). Отличие от C: проверка `entityIndex > tableCount`
/// в оригинале пропускает == tableCount (OOB); здесь >= — возврат.
pub fn reapply_decal(data: &SaveRestoreData, entry: &DecalList, adjacent: bool, world: &mut dyn DecalWorld) {
    let mut flags = entry.flags as i32;
    if adjacent && (flags & FDECAL_PERMANENT) != 0 {
        return;
    }
    let ei = entry.entity_index as i32;
    if ei < 0 || ei >= data.table_count {
        return;
    }
    let pent = data.table.get(ei as usize).map(|t| t.pent).unwrap_or(-1);
    let (mut entity_index, mut model_index) = (0i32, 0i32);
    if world.is_valid_edict(pent) {
        model_index = world.edict_modelindex(pent);
        entity_index = pent;
    }
    if world.restore_custom_decal(entry, pent, adjacent) {
        return;
    }
    let decal_index = world.decal_index(&fixed_str(&entry.name));
    if flags & FDECAL_STUDIO != 0 {
        world.create_studio_decal(entry.position, entry.impact_plane_normal, decal_index, entity_index, model_index, flags, &entry.studio_state);
    } else if adjacent && entity_index != 0 && !world.is_valid_edict(pent) {
        flags |= FDECAL_DONTSAVE;
        let testspot = [
            entry.position[0] + 5.0 * entry.impact_plane_normal[0],
            entry.position[1] + 5.0 * entry.impact_plane_normal[1],
            entry.position[2] + 5.0 * entry.impact_plane_normal[2],
        ];
        let testend = [
            entry.position[0] - 5.0 * entry.impact_plane_normal[0],
            entry.position[1] - 5.0 * entry.impact_plane_normal[1],
            entry.position[2] - 5.0 * entry.impact_plane_normal[2],
        ];
        let tr = world.trace_line(testspot, testend);
        if tr.fraction != 1.0 && !tr.all_solid {
            let dot = entry.impact_plane_normal[0] * tr.plane_normal[0]
                + entry.impact_plane_normal[1] * tr.plane_normal[1]
                + entry.impact_plane_normal[2] * tr.plane_normal[2];
            if dot >= 0.95 {
                entity_index = tr.ent_index;
                if entity_index > 0 {
                    model_index = tr.ent_modelindex;
                }
                world.create_decal(tr.endpos, decal_index, entity_index, model_index, flags, entry.scale);
            }
        }
    } else {
        world.create_decal(entry.position, decal_index, entity_index, model_index, flags, entry.scale);
    }
}

/// BF_Write* на signon (dedup: sizebuf). Реальная реализация — движок.
pub trait SoundSink {
    fn write_byte(&mut self, v: u8);
    fn write_word(&mut self, v: u16);
    fn write_vec3_coord(&mut self, v: Vec3);
    fn write_bytes(&mut self, data: &[u8]);
}

/// Запись svc_restoresound в signon (RestoreSound). Порядок/флаги — как в C.
/// Возвращает false при ранних выходах (место в буфере, attenuation/channel, невалидный edict).
pub fn restore_sound(
    entry: &SoundList,
    sound_index_of: &dyn Fn(&str) -> i32,
    ent_valid: bool,
    signon: &mut dyn SoundSink,
    signon_bytes_written: usize,
    signon_max_bytes: usize,
) -> bool {
    if signon_bytes_written + 20 >= signon_max_bytes {
        return false;
    }
    let name = fixed_str(&entry.name);
    let mut flags: i32 = 0;
    let sound_index: i32;
    let name_bytes = name.as_bytes();
    if name_bytes.first() == Some(&b'!') && name_bytes.get(1).map(|c| c.is_ascii_digit()).unwrap_or(false) {
        flags |= SND_SENTENCE;
        sound_index = q_atoi(&name[1..]);
    } else if name_bytes.first() == Some(&b'#') && name_bytes.get(1).map(|c| c.is_ascii_digit()).unwrap_or(false) {
        flags |= SND_SENTENCE;
        sound_index = q_atoi(&name[1..]) + 1536;
    } else {
        sound_index = sound_index_of(&name);
    }
    if entry.attenuation < 0.0 || entry.attenuation > 4.0 {
        return false;
    }
    if entry.channel > 7 {
        return false;
    }
    if !ent_valid {
        return false;
    }
    if entry.volume != VOL_NORM { flags |= SND_VOLUME; }
    if entry.attenuation != ATTN_NONE { flags |= SND_ATTENUATION; }
    if entry.pitch != PITCH_NORM { flags |= SND_PITCH; }
    if entry.looping == 0 { flags |= SND_STOP_LOOPING; }
    if sound_index > 255 { flags |= SND_LARGE_INDEX; }

    signon.write_byte(SVC_RESTORESOUND);
    signon.write_word(flags as u16);
    if flags & SND_LARGE_INDEX != 0 {
        signon.write_word(sound_index as u16);
    } else {
        signon.write_byte(sound_index as u8);
    }
    signon.write_byte(entry.channel);
    if flags & SND_VOLUME != 0 {
        signon.write_byte((entry.volume * 255.0) as u8);
    }
    if flags & SND_ATTENUATION != 0 {
        signon.write_byte((entry.attenuation * 64.0) as u8);
    }
    if flags & SND_PITCH != 0 {
        signon.write_byte(entry.pitch);
    }
    signon.write_word(entry.entnum as u16);
    signon.write_vec3_coord(entry.origin);
    signon.write_byte(entry.word_index);
    signon.write_bytes(&entry.sample_pos.to_le_bytes());
    signon.write_bytes(&entry.forced_end.to_le_bytes());
    true
}

// ---------------------------------------------------------------------------
// SV_ClearSaveDir / SV_IsValidSave / SV_AgeSaveList
// ---------------------------------------------------------------------------

/// SV_ClearSaveDir: удалить все save/*.hl? (только gamedir).
pub fn sv_clear_save_dir<F: SaveFs + ?Sized>(fs: &mut F) {
    for name in fs.search("save/*.hl?") {
        fs.delete(&name);
    }
}

#[derive(Clone, Debug, Default)]
pub struct SaveValidityEnv {
    pub background: bool,
    pub playback_demo: bool,
    pub server_initialized: bool,
    pub state_active: bool,
    /// svgame.physFuncs.SV_AllowSaveGame: None = хука нет
    pub allow_save_game: Option<bool>,
    pub dedicated: bool,
    pub client_active: bool,
    pub intermission: bool,
    pub max_clients: i32,
    pub client_spawned: bool,
    pub player_exists: bool,
    pub player_dead: bool,
    pub player_health: f32,
}

/// SV_IsValidSave. Сообщения Msg() опущены (env — снимок состояния).
pub fn sv_is_valid_save(env: &SaveValidityEnv) -> bool {
    if env.background {
        return false;
    }
    if env.playback_demo {
        return false;
    }
    if !env.server_initialized || !env.state_active {
        return false;
    }
    if let Some(allowed) = env.allow_save_game {
        if !allowed {
            return false;
        }
    }
    if !env.dedicated {
        if !env.client_active {
            return false;
        }
        if env.intermission {
            return false;
        }
        if env.max_clients != 1 {
            return false;
        }
    }
    if env.client_spawned {
        if !env.player_exists {
            return false;
        }
        if env.player_dead || env.player_health <= 0.0 {
            return false;
        }
        return true;
    }
    false
}

/// SV_AgeSaveList(pName, count): сдвиг quick05.sav<-quick04... , удаление последнего.
pub fn sv_age_save_list<F: SaveFs + ?Sized>(p_name: &str, mut count: i32, fs: &mut F) {
    let new_name0 = format!("save/{}{:02}.sav", p_name, count);
    let new_image0 = format!("save/{}{:02}.bmp", p_name, count);
    fs.delete(&new_name0);
    fs.delete(&new_image0);
    fs.free_image(&new_image0);
    while count > 0 {
        let (old_name, old_image) = if count == 1 {
            (format!("save/{}.sav", p_name), format!("save/{}.bmp", p_name))
        } else {
            (format!("save/{}{:02}.sav", p_name, count - 1), format!("save/{}{:02}.bmp", p_name, count - 1))
        };
        let new_name = format!("save/{}{:02}.sav", p_name, count);
        let new_image = format!("save/{}{:02}.bmp", p_name, count);
        fs.free_image(&old_image);
        fs.rename(&old_name, &new_name);
        fs.rename(&old_image, &new_image);
        count -= 1;
    }
}

// ---------------------------------------------------------------------------
// Directory copy/extract (внутри .sav после SaveRestore-данных)
// ---------------------------------------------------------------------------

/// SV_DirectoryCopy: на файл — имя[128] без пути (нулями до 128), i32 размер, тело.
pub fn sv_directory_copy<F: SaveFs + ?Sized>(p_path: &str, out: &mut dyn ByteSink, fs: &F) {
    for fname in fs.search(p_path) {
        let mut sz_name = [0u8; SAVENAME_LENGTH];
        copy_fixed(&mut sz_name, file_without_path(&fname));
        // В C Q_strncpy в memset-буфер 128: имя может занимать все 128 байт
        // без NUL при len>=128 — здесь copy_fixed оставляет последний байт нулём,
        // кроме случая ровно >=127; для byte-exact длинных имён см. SUMMARY.
        let short_name = file_without_path(&fname);
        if short_name.len() >= SAVENAME_LENGTH {
            sz_name.copy_from_slice(&short_name.as_bytes()[..SAVENAME_LENGTH]);
        }
        let file_size = fs.file_size(&fname);
        out.write_all(&sz_name);
        sink_write_i32(out, file_size);
        if let Some(bytes) = fs.read_file(&fname) {
            let n = (file_size.max(0) as usize).min(bytes.len());
            out.write_all(&bytes[..n]);
            if (file_size.max(0) as usize) > bytes.len() {
                out.write_all(&vec![0u8; file_size as usize - bytes.len()]);
            }
        }
    }
}

/// SV_DirectoryExtract: обратный разбор — save/<basename> на каждый файл.
pub fn sv_directory_extract<F: SaveFs + ?Sized>(p_file: &mut dyn ByteSource, file_count: i32, fs: &mut F) {
    for _ in 0..file_count.max(0) {
        let mut file_name = [0u8; SAVENAME_LENGTH];
        p_file.read_exact(&mut file_name);
        let file_size = src_read_i32(p_file);
        let sz_name = format!("save/{}", fixed_str(&file_name));
        let mut buf = vec![0u8; file_size.max(0) as usize];
        if !buf.is_empty() {
            p_file.read_exact(&mut buf);
        }
        fs.write_file(&sz_name, &buf);
    }
}

// ---------------------------------------------------------------------------
// SV_SaveInit / SV_SaveFinish
// ---------------------------------------------------------------------------

/// SV_SaveFinish: detach таблиц (free в Rust — drop), pSaveData освобождён вызывающим.
pub fn sv_save_finish(data: &mut SaveRestoreData) {
    let _ = data.detach_symbol_table();
    let _ = data.detach_entity_table();
}

/// SV_SaveInit(size): size<=0 -> 2MiB; 0xfff токенов; DLL-время.
pub fn sv_save_init(size: i32, num_entities: i32, time: f32) -> SaveRestoreData {
    let size = if size <= 0 { 0x200000 } else { size };
    let _ = num_entities; // ENTITYTABLE в C аллоцируется тем же блоком; здесь отдельно
    let mut data = SaveRestoreData::new(size);
    data.init_symbol_table(vec![None; 0xfff]);
    data.time = time;
    data.vec_landmark_offset = [0.0; 3];
    data.f_use_landmark = false;
    data.connection_count = 0;
    data
}

// ---------------------------------------------------------------------------
// SV_SaveGameStateGlobals
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct LightStyleInput {
    pub index: i32,
    pub pattern: String,
    pub time: f32,
}

#[derive(Clone, Debug)]
pub struct SaveGlobalsEnv {
    pub skill_level: i32,
    pub time: f32,
    pub sky_name: String,
    pub map_name: String,
    pub lightstyles: Vec<LightStyleInput>,
    pub sky_color: [i32; 3],
    pub sky_vec: Vec3,
    pub sky_dir: Vec3,
    pub sky_angle: f32,
    pub sky_speed: f32,
    /// NUM_FOR_EDICT(viewentity) или 1 — как в C (клиент/фолбэк считаются вызывающим)
    pub viewentity: i32,
    pub serverflags: i32,
    pub wateralpha: f32,
}

/// Сборка SAVE_HEADER из env (Cvar_VariableValue и т.п. уже разрешены вызывающим).
pub fn build_save_header(env: &SaveGlobalsEnv, connection_count: i32, entity_count: i32) -> SaveHeader {
    let mut h = SaveHeader::default();
    h.skill_level = env.skill_level;
    h.connection_count = connection_count;
    h.time = env.time;
    copy_fixed(&mut h.sky_name, if env.sky_name.is_empty() { "" } else { &env.sky_name });
    copy_fixed(&mut h.map_name, &env.map_name);
    h.light_style_count = env.lightstyles.iter().filter(|l| !l.pattern.is_empty()).count() as i32;
    h.entity_count = entity_count;
    h.sky_color_r = env.sky_color[0];
    h.sky_color_g = env.sky_color[1];
    h.sky_color_b = env.sky_color[2];
    h.sky_vec_x = env.sky_vec[0];
    h.sky_vec_y = env.sky_vec[1];
    h.sky_vec_z = env.sky_vec[2];
    h.sky_dir_x = env.sky_dir[0];
    h.sky_dir_y = env.sky_dir[1];
    h.sky_dir_z = env.sky_dir[2];
    h.sky_angle = env.sky_angle;
    h.sky_speed = env.sky_speed;
    h.viewentity = env.viewentity as i16;
    h.serverflags = env.serverflags;
    h.wateralpha = env.wateralpha;
    h
}

/// SV_SaveGameStateGlobals: порядок записей Save Header -> ETABLE xN ->
/// ADJACENCY xM -> LIGHTSTYLE xK. Хак pSaveData->time=0 перед записью
/// сохранён (FIELD_TIME delta — обязанность codec).
pub fn sv_save_game_state_globals(data: &mut SaveRestoreData, env: &SaveGlobalsEnv, codec: &mut dyn FieldCodec) {
    let header = build_save_header(env, data.connection_count, env_entity_count_fallback(data));
    let header_time = header.time;
    data.time = 0.0;
    codec.write_fields(data, "Save Header", SAVE_HEADER_DESC, &save_header_fields(&header));
    data.time = header_time;
    for i in 0..data.table_count.max(0) as usize {
        if let Some(e) = data.table.get(i).cloned() {
            codec.write_fields(data, "ETABLE", ENTITY_TABLE_DESC, &entity_table_fields(&e));
        }
    }
    for i in 0..data.connection_count.max(0) as usize {
        if i >= MAX_LEVEL_CONNECTIONS { break; }
        let l = data.level_list[i].clone();
        codec.write_fields(data, "ADJACENCY", ADJACENCY_DESC, &adjacency_fields(&l));
    }
    for ls in env.lightstyles.iter().filter(|l| !l.pattern.is_empty()) {
        let mut light = SaveLightStyle::default();
        light.index = ls.index;
        light.time = ls.time;
        copy_fixed(&mut light.style, &ls.pattern);
        codec.write_fields(data, "LIGHTSTYLE", LIGHTSTYLE_DESC, &lightstyle_fields(&light));
    }
}

fn env_entity_count_fallback(data: &SaveRestoreData) -> i32 {
    // В C entityCount = svgame.numEntities; в момент вызова table уже
    // инициализирована тем же числом — берём table_count.
    data.table_count
}

// ---------------------------------------------------------------------------
// SV_LoadSaveData / SV_ReadEntityTable / SV_ParseSaveTables
// ---------------------------------------------------------------------------

fn parse_token_symbols(region: &[u8], n_symbols: i32, tokens: &mut Vec<Option<String>>, define: &dyn Fn(&str, usize) -> bool) {
    let mut pos = 0usize;
    for i in 0..n_symbols.max(0) as usize {
        if pos >= region.len() {
            break;
        }
        if region[pos] != 0 {
            let end = region[pos..].iter().position(|&c| c == 0).map(|p| pos + p).unwrap_or(region.len());
            let tok = String::from_utf8_lossy(&region[pos..end]).into_owned();
            // Заполняем здесь: замыкание в коллсайтах не может одновременно
            // держать `&mut symbols` (Fn, не FnMut — E0499/E0596).
            if tokens.get(i).map(|s| s.is_none()).unwrap_or(false) {
                tokens[i] = Some(tok.clone());
            }
            let _ = define(&tok, i);
            pos = end;
        }
        // find next token (after next null)
        while pos < region.len() && region[pos] != 0 { pos += 1; }
        if pos < region.len() { pos += 1; } // сам NUL
    }
}

/// SV_LoadSaveData(level, источник save/<level>.hl1):
/// проверка SAVEFILE_HEADER/SAVEGAME_VERSION, sectionsInfo, буфер,
/// парсинг символ-таблицы, база данных — за токенами.
pub fn sv_load_save_data(level: &str, source: &mut dyn ByteSource) -> Option<SaveRestoreData> {
    let id = src_read_i32(source);
    let version = src_read_i32(source);
    if id != SAVEFILE_HEADER || version != SAVEGAME_VERSION {
        return None;
    }
    let mut sec_b = [0u8; 16];
    if !source.read_exact(&mut sec_b) {
        return None;
    }
    let sections = SaveFileSectionsInfo::from_bytes_le(&sec_b);
    let total = sections.sum_bytes();
    if total < 0 || sections.n_bytes_symbols < 0 {
        return None;
    }
    let mut all = vec![0u8; total as usize];
    if total > 0 && !source.read_exact(&mut all) {
        return None;
    }
    let n_sym_bytes = sections.n_bytes_symbols as usize;
    let mut symbols: Vec<Option<String>> = vec![None; sections.n_symbols.max(0) as usize];
    if sections.n_bytes_symbols > 0 {
        let region = all.get(..n_sym_bytes).unwrap_or(&[]);
        parse_token_symbols(region, sections.n_symbols, &mut symbols, &|_, _| true);
    }
    let size = total - sections.n_bytes_symbols;
    let mut data = SaveRestoreData::from_buffer(all, n_sym_bytes, size);
    data.init_symbol_table(symbols);
    data.connection_count = 0;
    data.f_use_landmark = true;
    data.time = 0.0;
    data.vec_landmark_offset = [0.0; 3];
    data.set_current_map_name(level);
    Some(data)
}

/// SV_ReadEntityTable: alloc tableCount записей (pent=i), затем ETABLE xN.
pub fn sv_read_entity_table(data: &mut SaveRestoreData, codec: &mut dyn FieldCodec) {
    let n = data.table_count.max(0) as usize;
    data.init_entity_table(vec![EntityTable::default(); n]);
    for i in 0..n {
        let vals = codec.read_fields(data, "ETABLE", ENTITY_TABLE_DESC);
        apply_entity_table_fields(&mut data.table[i], &vals);
    }
}

/// SV_ParseSaveTables: Save Header -> ETABLE -> ADJACENCY -> LIGHTSTYLE.
/// setup_lightstyles: вызывающий очищает свои lightstyles до вызова
/// (в C Q_memset внутри); apply вызывается на каждую записанную запись.
/// Возвращает заголовок.
pub fn sv_parse_save_tables(
    data: &mut SaveRestoreData,
    codec: &mut dyn FieldCodec,
    setup_lightstyles: bool,
    apply_lightstyle: &dyn Fn(i32, &str, f32),
) -> SaveHeader {
    let vals = codec.read_fields(data, "Save Header", SAVE_HEADER_DESC);
    let mut header = SaveHeader::default();
    apply_save_header_fields(&mut header, &vals);
    data.connection_count = header.connection_count;
    data.time = header.time;
    data.f_use_landmark = true;
    data.vec_landmark_offset = [0.0; 3];
    data.table_count = header.entity_count;
    sv_read_entity_table(data, codec);
    for i in 0..data.connection_count.max(0) as usize {
        if i >= MAX_LEVEL_CONNECTIONS { break; }
        let vals = codec.read_fields(data, "ADJACENCY", ADJACENCY_DESC);
        apply_adjacency_fields(&mut data.level_list[i], &vals);
    }
    for _ in 0..header.light_style_count.max(0) {
        let vals = codec.read_fields(data, "LIGHTSTYLE", LIGHTSTYLE_DESC);
        if setup_lightstyles {
            let mut light = SaveLightStyle::default();
            apply_lightstyle_fields(&mut light, &vals);
            apply_lightstyle(light.index, &fixed_str(&light.style), light.time);
        }
    }
    header
}

// ---------------------------------------------------------------------------
// Entity patch (.hl3)
// ---------------------------------------------------------------------------

/// SV_EntityPatchWrite: i32 count(FENTTABLE_REMOVED), затем i32 индексы.
pub fn sv_entity_patch_write(data: &SaveRestoreData, out: &mut dyn ByteSink) {
    let mut size: i32 = 0;
    for e in data.table.iter().take(data.table_count.max(0) as usize) {
        if e.flags & FENTTABLE_REMOVED != 0 {
            size += 1;
        }
    }
    sink_write_i32(out, size);
    for (i, e) in data.table.iter().take(data.table_count.max(0) as usize).enumerate() {
        if e.flags & FENTTABLE_REMOVED != 0 {
            sink_write_i32(out, i as i32);
        }
    }
}

/// SV_EntityPatchRead: flags = FENTTABLE_REMOVED (присваиванием, как в C).
/// В C индекс не проверяется; здесь выход за таблицу пропускается.
pub fn sv_entity_patch_read(data: &mut SaveRestoreData, source: &mut dyn ByteSource) {
    let size = src_read_i32(source);
    for _ in 0..size.max(0) {
        let id = src_read_i32(source);
        if id >= 0 && (id as usize) < data.table.len() {
            data.table[id as usize].flags = FENTTABLE_REMOVED;
        }
    }
}

// ---------------------------------------------------------------------------
// Client state (.hl2): SaveClientState / LoadClientState
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct ClientStateEnv {
    pub decals: Vec<DecalList>,
    pub static_entities: Vec<StaticEntity>,
    pub dynamic_sounds: Vec<SoundList>,
    /// (curtrack, looptrack, position); запись только при !changelevel
    pub music: Option<(String, String, i64)>,
    pub changelevel: bool,
}

fn write_name_size<S: ByteSink + ?Sized>(out: &mut S, name: &str) {
    // byte nameSize = strlen+1 (с NUL), пишем имя с NUL
    sink_write_u8(out, (name.len() + 1) as u8);
    out.write_all(name.as_bytes());
    sink_write_u8(out, 0);
}
fn read_name_size<S: ByteSource + ?Sized>(src: &mut S) -> String {
    let n = src_read_u8(src) as usize;
    let mut b = vec![0u8; n];
    if n > 0 {
        src.read_exact(&mut b);
    }
    fixed_str(&b)
}

/// SV_SaveClientState: header VALV/0x68, placeholder секций, decals,
/// static, sounds (!changelevel), music (!changelevel), seek назад и
/// запись реальных offsets. Формат записей — по FS_Write в оригинале.
pub fn sv_save_client_state(data: &SaveRestoreData, env: &ClientStateEnv, out: &mut dyn ByteSink) {
    sink_write_i32(out, SAVEFILE_HEADER);
    sink_write_i32(out, CLIENT_SAVEGAME_VERSION);
    let mut sections = ClientSections::default();
    let header_offset = out.tell();
    out.write_all(&sections.to_bytes_le());

    // DECALS
    sections.offsets[LUMP_DECALS_OFFSET] = out.tell() as i32;
    sink_write_i32(out, env.decals.len() as i32);
    for entry in &env.decals {
        let local_pos = if data.f_use_landmark && (entry.flags as i32 & FDECAL_USE_LANDMARK) != 0 {
            [
                entry.position[0] - data.vec_landmark_offset[0],
                entry.position[1] - data.vec_landmark_offset[1],
                entry.position[2] - data.vec_landmark_offset[2],
            ]
        } else {
            entry.position
        };
        let name = fixed_str(&entry.name);
        sink_write_vec3(out, local_pos);
        write_name_size(out, &name);
        sink_write_i16(out, entry.entity_index);
        sink_write_u8(out, entry.flags);
        sink_write_word(out, (entry.scale * 4096.0) as u16);
        sink_write_vec3(out, entry.impact_plane_normal);
        if entry.flags as i32 & FDECAL_STUDIO != 0 {
            out.write_all(&entry.studio_state.to_bytes_le());
        }
    }

    // STATIC
    if !env.static_entities.is_empty() {
        sections.offsets[LUMP_STATIC_OFFSET] = out.tell() as i32;
        sink_write_i32(out, env.static_entities.len() as i32);
    }
    for entry in &env.static_entities {
        write_name_size(out, &fixed_str(&entry.model));
        sink_write_vec3(out, entry.origin);
        sink_write_vec3(out, entry.angles);
        sink_write_u8(out, entry.sequence);
        sink_write_u8(out, entry.frame);
        sink_write_i16(out, entry.colormap);
        sink_write_u8(out, entry.skin);
        sink_write_u8(out, entry.rendermode);
        if entry.rendermode != K_RENDER_NORMAL {
            sink_write_u8(out, entry.renderamt);
            out.write_all(&[entry.rendercolor.r, entry.rendercolor.g, entry.rendercolor.b]);
            sink_write_u8(out, entry.renderfx);
        }
    }

    // DYNAMIC SOUNDS (не через transition)
    if !env.changelevel && !env.dynamic_sounds.is_empty() {
        sections.offsets[LUMP_SOUNDS_OFFSET] = out.tell() as i32;
        sink_write_i32(out, env.dynamic_sounds.len() as i32);
    }
    if !env.changelevel {
        for entry in &env.dynamic_sounds {
            write_name_size(out, &fixed_str(&entry.name));
            sink_write_vec3(out, entry.origin);
            sink_write_i16(out, entry.entnum);
            sink_write_f32(out, entry.volume);
            sink_write_f32(out, entry.attenuation);
            sink_write_i32(out, entry.looping);
            sink_write_u8(out, entry.channel);
            sink_write_u8(out, entry.pitch);
            sink_write_u8(out, entry.word_index);
            sink_write_f64(out, entry.sample_pos);
            sink_write_f64(out, entry.forced_end);
        }
    }

    // MUSIC (не через transition)
    if !env.changelevel {
        if let Some((cur, loop_, position)) = &env.music {
            sections.offsets[LUMP_MUSIC_OFFSET] = out.tell() as i32;
            write_name_size(out, cur);
            write_name_size(out, loop_);
            out.write_all(&position.to_le_bytes());
        }
    }

    out.seek(header_offset);
    out.write_all(&sections.to_bytes_le());
}

pub trait ClientHooks {
    fn reapply_decal(&mut self, data: &SaveRestoreData, entry: &DecalList, adjacent: bool);
    fn clear_static_entities(&mut self) {}
    fn create_static_entity(&mut self, entry: &StaticEntity);
    fn restore_sound(&mut self, entry: &SoundList);
    fn music_stufftext(&mut self, curtrack: &str, looptrack: &str, position: i32);
}

/// SV_LoadClientState: decals всегда (если секция есть), static/sounds/music
/// только при !adjacent. Возвращает false при битой шапке VALV/версии.
pub fn sv_load_client_state(
    data: &mut SaveRestoreData,
    source: &mut dyn ByteSource,
    adjacent: bool,
    hooks: &mut dyn ClientHooks,
) -> bool {
    if src_read_i32(source) != SAVEFILE_HEADER {
        return false;
    }
    if src_read_i32(source) != CLIENT_SAVEGAME_VERSION {
        return false;
    }
    let mut sec_b = [0u8; 16];
    source.read_exact(&mut sec_b);
    let sections = ClientSections::from_bytes_le(&sec_b);

    if sections.offsets[LUMP_DECALS_OFFSET] != -1 {
        source.seek(sections.offsets[LUMP_DECALS_OFFSET] as i64);
        let decal_count = src_read_i32(source);
        for _ in 0..decal_count.max(0) {
            let mut entry = DecalList::default();
            let local_pos = src_read_vec3(source);
            let name = read_name_size(source);
            copy_fixed(&mut entry.name, &name);
            entry.entity_index = src_read_i16(source);
            entry.flags = src_read_u8(source);
            let decal_scale = src_read_u16(source);
            entry.impact_plane_normal = src_read_vec3(source);
            if data.f_use_landmark && (entry.flags as i32 & FDECAL_USE_LANDMARK) != 0 {
                entry.position = [
                    local_pos[0] + data.vec_landmark_offset[0],
                    local_pos[1] + data.vec_landmark_offset[1],
                    local_pos[2] + data.vec_landmark_offset[2],
                ];
            } else {
                entry.position = local_pos;
            }
            entry.scale = decal_scale as f32 / 4096.0;
            if entry.flags as i32 & FDECAL_STUDIO != 0 {
                let mut b = [0u8; 12];
                source.read_exact(&mut b);
                entry.studio_state = ModelState::from_bytes_le(&b);
            }
            hooks.reapply_decal(data, &entry, adjacent);
        }
    }

    if sections.offsets[LUMP_STATIC_OFFSET] != -1 && !adjacent {
        source.seek(sections.offsets[LUMP_STATIC_OFFSET] as i64);
        let count = src_read_i32(source);
        hooks.clear_static_entities();
        for i in 0..count.max(0) {
            if i as usize >= MAX_STATIC_ENTITIES {
                break;
            }
            let mut entry = StaticEntity::default();
            let model = read_name_size(source);
            copy_fixed(&mut entry.model, &model);
            entry.origin = src_read_vec3(source);
            entry.angles = src_read_vec3(source);
            entry.sequence = src_read_u8(source);
            entry.frame = src_read_u8(source);
            entry.colormap = src_read_i16(source);
            entry.skin = src_read_u8(source);
            entry.rendermode = src_read_u8(source);
            if entry.rendermode != K_RENDER_NORMAL {
                entry.renderamt = src_read_u8(source);
                let mut c = [0u8; 3];
                source.read_exact(&mut c);
                entry.rendercolor = Color24 { r: c[0], g: c[1], b: c[2] };
                entry.renderfx = src_read_u8(source);
            }
            hooks.create_static_entity(&entry);
        }
    }

    if sections.offsets[LUMP_SOUNDS_OFFSET] != -1 && !adjacent {
        source.seek(sections.offsets[LUMP_SOUNDS_OFFSET] as i64);
        let sound_count = src_read_i32(source);
        // В C массив на стеке MAX_CHANNELS без проверки; здесь Vec (см. SUMMARY).
        for _ in 0..sound_count.max(0) {
            let mut entry = SoundList::default();
            let name = read_name_size(source);
            copy_fixed(&mut entry.name, &name);
            entry.origin = src_read_vec3(source);
            entry.entnum = src_read_i16(source);
            entry.volume = src_read_f32(source);
            entry.attenuation = src_read_f32(source);
            entry.looping = src_read_i32(source);
            entry.channel = src_read_u8(source);
            entry.pitch = src_read_u8(source);
            entry.word_index = src_read_u8(source);
            entry.sample_pos = src_read_f64(source);
            entry.forced_end = src_read_f64(source);
            hooks.restore_sound(&entry);
        }
    }

    if sections.offsets[LUMP_MUSIC_OFFSET] != -1 && !adjacent {
        source.seek(sections.offsets[LUMP_MUSIC_OFFSET] as i64);
        let curtrack = read_name_size(source);
        let looptrack = read_name_size(source);
        // В C читается sizeof(int) при записи fs_offset_t — повторяем как есть.
        let position = src_read_i32(source);
        hooks.music_stufftext(&curtrack, &looptrack, position);
    }
    true
}

// ---------------------------------------------------------------------------
// SV_SaveGameState / SV_LoadGameState
// ---------------------------------------------------------------------------

pub struct SaveGameStateParams<'a> {
    pub map_name: String,
    pub num_entities: i32,
    pub time: f32,
    /// pfnParmsChangeLevel: заполняет levelList/connectionCount у DLL
    pub parms_change_level: &'a dyn Fn(&mut SaveRestoreData),
    /// pfnSave(pent, pSaveData): пишет данные энтити и поля слота таблицы.
    /// pent слота предустановлен в индекс (EDICT_NUM(i)).
    pub save_entity: &'a dyn Fn(&mut SaveRestoreData, &mut EntityTable),
    /// pent->v.flags & FL_CLIENT для маркировки FENTTABLE_PLAYER
    pub entity_is_client: &'a dyn Fn(i32) -> bool,
}

pub struct SaveGameStateOutput {
    pub data: SaveRestoreData,
    /// содержимое save/<map>.hl3 (SV_EntityPatchWrite)
    pub patch: Vec<u8>,
}

/// SV_SaveGameState: данные сущностей -> заголовки/таблицы -> символы ->
/// файл .hl1 (id, version, sectionsInfo, symbols, dataHeaders, data) + patch.
/// Клиентское состояние (.hl2) пишет вызывающий через sv_save_client_state.
pub fn sv_save_game_state(
    params: &SaveGameStateParams,
    globals_env: &SaveGlobalsEnv,
    codec: &mut dyn FieldCodec,
    out_hl1: &mut dyn ByteSink,
) -> Option<SaveGameStateOutput> {
    let mut data = sv_save_init(0, params.num_entities, params.time);
    let _ = &params.map_name; // имя файла save/<sv.name>.hl1 решает вызывающий (sink)

    let data_start = data.cur_pos_index();
    let n = params.num_entities.max(0) as usize;
    data.init_entity_table(vec![EntityTable::default(); n]);

    (params.parms_change_level)(&mut data);

    for i in 0..params.num_entities.max(0) {
        let idx = i as usize;
        let mut entry = std::mem::take(&mut data.table[idx]);
        (params.save_entity)(&mut data, &mut entry);
        if (params.entity_is_client)(i) {
            entry.flags |= FENTTABLE_PLAYER;
        }
        if !entry.classname.is_empty() && entry.size != 0 {
            entry.id = i;
        }
        data.table[idx] = entry;
        data.current_index += 1;
    }
    let after_entities = data.cur_pos_index();
    let n_bytes_data = (after_entities - data_start) as i32;

    let headers_start = data.cur_pos_index();
    sv_save_game_state_globals(&mut data, globals_env, codec);
    let headers_end = data.cur_pos_index();
    let n_bytes_data_headers = (headers_end - headers_start) as i32;

    let symbols_start = data.cur_pos_index();
    let tok_count = data.token_count();
    for i in 0..tok_count {
        let tok = data.string_from_symbol(i).to_string();
        let tok = if tok.is_empty() { String::new() } else { tok };
        let mut bytes = tok.into_bytes();
        bytes.push(0);
        if !data.write(&bytes) {
            break;
        }
    }
    let symbols_end = data.cur_pos_index();
    let n_bytes_symbols = (symbols_end - symbols_start) as i32;

    let info = SaveFileSectionsInfo {
        n_bytes_symbols,
        n_symbols: data.token_count(),
        n_bytes_data_headers,
        n_bytes_data,
    };

    sink_write_i32(out_hl1, SAVEFILE_HEADER);
    sink_write_i32(out_hl1, SAVEGAME_VERSION);
    out_hl1.write_all(&info.to_bytes_le());
    let sym = data.slice_abs(symbols_start, symbols_end).to_vec();
    out_hl1.write_all(&sym);
    let hdr = data.slice_abs(headers_start, headers_end).to_vec();
    out_hl1.write_all(&hdr);
    let dat = data.slice_abs(data_start, after_entities).to_vec();
    out_hl1.write_all(&dat);

    let mut patch_file = MemoryFile::default();
    sv_entity_patch_write(&data, &mut patch_file);
    let patch = patch_file.into_bytes();
    Some(SaveGameStateOutput { data, patch })
}

pub trait LoadApplier {
    fn set_cvar_float(&mut self, name: &str, v: f32);
    fn set_cvar(&mut self, name: &str, v: &str);
    fn set_map_name(&mut self, name: &str);
    fn set_serverflags(&mut self, v: i32);
}

pub trait LoadHooks {
    /// pfnCreateEntitiesInRestoreList: true = DLL обработала сама.
    fn create_entities_in_restore_list(&mut self, data: &mut SaveRestoreData, create_players: bool) -> bool;
    fn init_edict(&mut self, idx: i32);
    /// SV_AllocPrivateData(existing=-1 для NULL, classname) -> pent индекс / -1
    fn alloc_private_data(&mut self, existing: i32, classname: &str) -> i32;
    /// pfnRestore -> код возврата
    fn restore(&mut self, pent: i32, data: &mut SaveRestoreData, global_entity: bool) -> i32;
    fn mark_killme(&mut self, pent: i32);
    fn is_valid_edict(&self, idx: i32) -> bool;
}

#[derive(Clone, Debug)]
pub struct LoadOutcome {
    pub header: SaveHeader,
    pub viewentity: i32,
    pub time: f32,
}

/// SV_LoadGameState(level, createPlayers): загрузка .hl1, применение шапки
/// (cvars/sky/serverflags/wateralpha с совместимостью <=0 -> 1.0), создание
/// и спавн энтити, восстановление камеры. Клиентское состояние и patch
/// применяются вызывающим рядом (см. SUMMARY).
pub fn sv_load_game_state(
    level: &str,
    create_players: bool,
    source: &mut dyn ByteSource,
    patch_source: Option<&mut dyn ByteSource>,
    codec: &mut dyn FieldCodec,
    applier: &mut dyn LoadApplier,
    hooks: &mut dyn LoadHooks,
    max_clients: i32,
    changelevel: bool,
) -> Option<LoadOutcome> {
    let mut data = sv_load_save_data(level, source)?;
    let header = sv_parse_save_tables(&mut data, codec, true, &|_, _, _| {});
    if let Some(ps) = patch_source {
        sv_entity_patch_read(&mut data, ps);
    }
    applier.set_cvar_float("skill", header.skill_level as f32);
    applier.set_map_name(&fixed_str(&header.map_name));
    applier.set_cvar("sv_skyname", &fixed_str(&header.sky_name));
    applier.set_cvar_float("sv_skycolor_r", header.sky_color_r as f32);
    applier.set_cvar_float("sv_skycolor_g", header.sky_color_g as f32);
    applier.set_cvar_float("sv_skycolor_b", header.sky_color_b as f32);
    applier.set_cvar_float("sv_skyvec_x", header.sky_vec_x);
    applier.set_cvar_float("sv_skyvec_y", header.sky_vec_y);
    applier.set_cvar_float("sv_skyvec_z", header.sky_vec_z);
    applier.set_cvar_float("sv_skydir_x", header.sky_dir_x);
    applier.set_cvar_float("sv_skydir_y", header.sky_dir_y);
    applier.set_cvar_float("sv_skydir_z", header.sky_dir_z);
    applier.set_cvar_float("sv_skyangle", header.sky_angle);
    applier.set_cvar_float("sv_skyspeed", header.sky_speed);
    applier.set_serverflags(header.serverflags);
    let wateralpha = if header.wateralpha <= 0.0 { 1.0 } else { header.wateralpha };
    applier.set_cvar_float("sv_wateralpha", wateralpha);

    data.rebase();

    if !hooks.create_entities_in_restore_list(&mut data, create_players) {
        let count = data.table_count.max(0) as usize;
        for i in 0..count {
            let (eid, class, size, flags) = {
                let e = &data.table[i];
                (e.id, e.classname.clone(), e.size, e.flags)
            };
            let mut pent: i32 = -1;
            if !class.is_empty() && size != 0 && flags & FENTTABLE_REMOVED == 0 {
                if eid == 0 {
                    // worldspawn
                    hooks.init_edict(0);
                    pent = hooks.alloc_private_data(0, &class);
                } else if eid > 0 && eid < max_clients + 1 {
                    if create_players {
                        pent = hooks.alloc_private_data(eid, &class);
                    }
                } else {
                    pent = hooks.alloc_private_data(-1, &class);
                }
            }
            data.table[i].pent = pent;
        }
    }

    let count = data.table_count.max(0) as usize;
    for i in 0..count {
        let (pent, location) = {
            let e = &data.table[i];
            (e.pent, e.location)
        };
        data.seek(location);
        if pent >= 0 {
            if hooks.restore(pent, &mut data, false) < 0 {
                data.table[i].pent = -1;
                hooks.mark_killme(pent);
            }
        }
    }

    // камера: bound(0, (word)viewentity, tableCount); viewentity==1 -> 0
    let mut viewentity: i32 = 0;
    if count > 0 {
        let idx = (header.viewentity as u16 as i32).clamp(0, count as i32 - 1) as usize;
        let pent = data.table[idx].pent;
        if hooks.is_valid_edict(pent) && !changelevel {
            viewentity = pent;
        }
        if viewentity == 1 {
            viewentity = 0;
        }
    }
    let time = header.time;
    sv_save_finish(&mut data);
    Some(LoadOutcome { header, viewentity, time })
}

// ---------------------------------------------------------------------------
// SV_FindGlobalEntity / SV_CreateEntityTransitionList / SV_LoadAdjacentEnts
// ---------------------------------------------------------------------------

pub trait GlobalFinder {
    fn find_by_globalname(&self, globalname: &str) -> i32;
    fn class_name_of(&self, idx: i32) -> String;
    fn is_valid(&self, idx: i32) -> bool;
}

/// SV_FindGlobalEntity: поиск по globalname + совпадение classname, иначе -1.
pub fn sv_find_global_entity(classname: &str, globalname: &str, finder: &dyn GlobalFinder) -> i32 {
    let pent = finder.find_by_globalname(globalname);
    if finder.is_valid(pent) {
        if finder.class_name_of(pent) != classname {
            return -1;
        }
        return pent;
    }
    -1
}

pub trait TransitionHooks {
    /// pfnCreateEntitiesInTransitionList: true = DLL обработала сама.
    fn create_entities_in_transition_list(&mut self, data: &mut SaveRestoreData, level_mask: i32) -> bool;
    fn alloc_private_data(&mut self, existing: i32, classname: &str) -> i32;
    /// edict существует и не free (игроковая ветка)
    fn player_edict_usable(&self, idx: i32) -> bool;
    fn is_valid_edict(&self, idx: i32) -> bool;
    fn restore(&mut self, pent: i32, data: &mut SaveRestoreData, global_entity: bool) -> i32;
    fn find_global_entity(&mut self, classname: &str, globalname: &str) -> i32;
    fn mark_killme(&mut self, pent: i32);
    fn entity_in_solid(&self, pent: i32) -> bool;
    fn free_old_entities(&mut self);
}

/// SV_CreateEntityTransitionList(levelMask) -> movedCount.
pub fn sv_create_entity_transition_list(
    data: &mut SaveRestoreData,
    level_mask: i32,
    codec: &mut dyn FieldCodec,
    hooks: &mut dyn TransitionHooks,
    max_clients: i32,
) -> i32 {
    let mut moved_count: i32 = 0;
    if !hooks.create_entities_in_transition_list(data, level_mask) {
        let count = data.table_count.max(0) as usize;
        for i in 0..count {
            let (eid, class, size, flags) = {
                let e = &data.table[i];
                (e.id, e.classname.clone(), e.size, e.flags)
            };
            let mut pent: i32 = -1;
            if size != 0 && eid != 0 {
                if !class.is_empty() {
                    let active = flags & level_mask != 0;
                    if eid > 0 && eid < max_clients + 1 {
                        if active && hooks.player_edict_usable(eid) {
                            pent = hooks.alloc_private_data(eid, &class);
                        }
                    } else if active {
                        pent = hooks.alloc_private_data(-1, &class);
                    }
                }
            }
            data.table[i].pent = pent;
        }
    }

    data.rebase();

    let count = data.table_count.max(0) as usize;
    for i in 0..count {
        let (pent, location, flags, class) = {
            let e = &data.table[i];
            (e.pent, e.location, e.flags, e.classname.clone())
        };
        data.current_index = i as i32;
        data.seek(location);
        if hooks.is_valid_edict(pent) && (flags & level_mask) != 0 {
            if flags & FENTTABLE_GLOBAL != 0 {
                let vals = codec.read_fields(data, "ENTVARS", ENTVARS_DESC);
                let mut tmp = EntvarsMini::default();
                apply_entvars_fields(&mut tmp, &vals);
                // reset указателей, чтобы DLL читала с начала энтити
                data.seek(location);
                let p_new = hooks.find_global_entity(&tmp.classname, &tmp.globalname);
                let _ = &class;
                if hooks.restore(pent, data, true) > 0 {
                    moved_count += 1;
                } else {
                    if hooks.is_valid_edict(p_new) {
                        data.table[i].pent = p_new;
                    }
                    hooks.mark_killme(pent);
                }
            } else {
                if hooks.restore(pent, data, false) < 0 {
                    hooks.mark_killme(pent);
                } else if flags & FENTTABLE_PLAYER == 0 && hooks.entity_in_solid(pent) {
                    hooks.mark_killme(pent);
                } else {
                    data.table[i].flags = FENTTABLE_REMOVED;
                    moved_count += 1;
                }
            }
            hooks.free_old_entities();
        }
    }
    moved_count
}

pub trait AdjacentHooks {
    /// pfnParmsChangeLevel в currentLevelData текущего уровня.
    fn parms_change_level(&mut self, current: &mut SaveRestoreData);
    fn load_save_data(&mut self, map: &str) -> Option<SaveRestoreData>;
    fn entity_patch_read(&mut self, data: &mut SaveRestoreData, map: &str);
    fn entity_patch_write(&mut self, data: &SaveRestoreData, map: &str);
    fn create_entity_transition_list(&mut self, data: &mut SaveRestoreData, flags: i32) -> i32;
    fn load_client_state_adjacent(&mut self, data: &mut SaveRestoreData, map: &str);
    fn current_time(&self) -> f32;
    fn sv_name(&self) -> String;
    fn save_finish(&mut self, data: SaveRestoreData);
    fn host_error(&mut self, msg: &str);
}

/// SV_LoadAdjacentEnts(pOldLevel, pLandmarkName): слияние соседних уровней.
/// Ошибка "нет соединения" — Host_Error у вызывающего (здесь Err + host_error).
pub fn sv_load_adjacent_ents(
    p_old_level: &str,
    p_landmark_name: &str,
    codec: &mut dyn FieldCodec,
    hooks: &mut dyn AdjacentHooks,
) -> Result<(), String> {
    let mut current = SaveRestoreData::new(0);
    hooks.parms_change_level(&mut current);
    let mut found_previous = false;
    let conn = current.connection_count.max(0) as usize;
    let mut moved_count: i32 = 0;
    for i in 0..conn.min(MAX_LEVEL_CONNECTIONS) {
        let map_name_i = fixed_str(&current.level_list[i].map_name);
        if str_eq_ignore_case(&map_name_i, p_old_level) {
            found_previous = true;
        }
        // только один раз на карту
        let mut dup = false;
        for test in 0..i {
            if fixed_str(&current.level_list[test].map_name) == map_name_i {
                dup = true;
                break;
            }
        }
        if dup {
            continue;
        }
        if let Some(mut p_save) = hooks.load_save_data(&map_name_i) {
            let _hdr = sv_parse_save_tables(&mut p_save, codec, false, &|_, _, _| {});
            hooks.entity_patch_read(&mut p_save, &map_name_i);
            p_save.time = hooks.current_time();
            p_save.f_use_landmark = true;
            let cur_origin = landmark_origin(&current, p_landmark_name);
            let adj_origin = landmark_origin(&p_save, p_landmark_name);
            p_save.vec_landmark_offset = [
                cur_origin[0] - adj_origin[0],
                cur_origin[1] - adj_origin[1],
                cur_origin[2] - adj_origin[2],
            ];
            let mut flags: i32 = 0;
            if map_name_i == p_old_level {
                flags |= FENTTABLE_PLAYER;
            }
            let sv_name = hooks.sv_name();
            let mut index: i32 = -1;
            loop {
                index = entry_in_table(&p_save, &sv_name, index);
                if index < 0 {
                    break;
                }
                flags |= 1i32 << index;
            }
            if flags != 0 {
                moved_count = hooks.create_entity_transition_list(&mut p_save, flags);
            }
            if moved_count != 0 {
                hooks.entity_patch_write(&p_save, &map_name_i);
            }
            hooks.load_client_state_adjacent(&mut p_save, &map_name_i);
            hooks.save_finish(p_save);
        }
    }
    if !found_previous {
        let msg = format!(
            "Level transition ERROR\nCan't find connection to {} from {}\n",
            p_old_level,
            hooks.sv_name()
        );
        hooks.host_error(&msg);
        return Err(msg);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// SV_ChangeLevel
// ---------------------------------------------------------------------------

pub trait ChangeLevelEnv {
    fn server_active(&self) -> bool;
    fn net_config(&mut self, multiplayer: bool);
    fn save_game_state(&mut self) -> Option<SaveRestoreData>;
    fn save_finish(&mut self, data: SaveRestoreData);
    fn inactivate_clients(&mut self);
    fn deactivate_server(&mut self);
    fn spawn_server(&mut self, level: &str, startspot: Option<&str>) -> bool;
    fn level_init(&mut self, level: &str, oldlevel: Option<&str>, startspot: Option<&str>, load_from_saved: bool);
    fn activate_server(&mut self);
    fn set_background(&mut self, v: bool);
    fn set_sv_changelevel(&mut self, v: bool);
    fn set_globals_changelevel(&mut self, v: bool);
    fn set_loadgame(&mut self, v: bool);
    fn set_paused(&mut self, v: bool);
    fn multiplayer(&self) -> bool;
    fn old_level(&self) -> String;
}

/// SV_ChangeLevel(loadfromsavedgame, mapname, start).
pub fn sv_change_level(load_from_saved: bool, mapname: &str, start: Option<&str>, env: &mut dyn ChangeLevelEnv) {
    if !env.server_active() {
        return;
    }
    let startspot: Option<String> = start.map(|s| s.chars().take(MAX_STRING).collect());
    env.net_config(env.multiplayer());
    let oldlevel = env.old_level();
    env.set_background(false);
    env.set_sv_changelevel(true);

    let mut p_save: Option<SaveRestoreData> = None;
    if load_from_saved {
        env.set_globals_changelevel(true);
        p_save = env.save_game_state();
        env.set_loadgame(true);
    }
    env.inactivate_clients();
    env.deactivate_server();
    if !env.spawn_server(mapname, startspot.as_deref()) {
        return;
    }
    if load_from_saved {
        if let Some(d) = p_save.take() {
            env.save_finish(d);
        }
        env.set_globals_changelevel(true);
        env.level_init(mapname, Some(&oldlevel), startspot.as_deref(), true);
        env.set_paused(true);
        env.set_loadgame(true);
    } else {
        env.level_init(mapname, None, None, false);
    }
    env.activate_server();
}

// ---------------------------------------------------------------------------
// SV_SaveGameSlot / SV_SaveReadHeader / SV_LoadGame / SV_SaveGame /
// SV_GetLatestSave / SV_SaveGetName / SV_GetComment
// ---------------------------------------------------------------------------

pub trait SaveSlotEnv {
    fn save_game_state(&mut self) -> Option<SaveRestoreData>;
    fn map_name(&self) -> String;
    fn save_global_state(&mut self, data: &mut SaveRestoreData, codec: &mut dyn FieldCodec);
    fn add_saveshot_command(&mut self, save_name: &str);
    fn on_token_overflow(&mut self) {}
}

/// SV_SaveGameSlot(pSaveName, pSaveComment, sink=save/<name>.sav) -> 1/0.
/// Формат: JSAV, version, size(без токенов), tokenCount, tokenSize,
/// токены, данные (GameHeader+globalstate), directory "save/*.hl?".
pub fn sv_save_game_slot(
    p_save_name: &str,
    p_save_comment: &str,
    env: &mut dyn SaveSlotEnv,
    codec: &mut dyn FieldCodec,
    fs: &mut dyn SaveFs,
    out: &mut dyn ByteSink,
) -> i32 {
    let Some(mut first) = env.save_game_state() else { return 0 };
    sv_save_finish(&mut first);
    drop(first);

    let mut data = sv_save_init(0, 0, 0.0);
    let hl_path = "save/*.hl?";
    let mut game_header = GameHeader::default();
    game_header.map_count = sv_map_count(fs, hl_path);
    copy_fixed(&mut game_header.map_name, &env.map_name());
    copy_fixed(&mut game_header.comment, p_save_comment);
    codec.write_fields(&mut data, "GameHeader", GAME_HEADER_DESC, &game_header_fields(&game_header));
    env.save_global_state(&mut data, codec);

    let token_start = data.cur_pos_index();
    let tok_count = data.token_count();
    for i in 0..tok_count {
        let tok = data.string_from_symbol(i).to_string();
        let mut bytes = tok.into_bytes();
        bytes.push(0);
        if !data.write(&bytes) {
            env.on_token_overflow();
            break;
        }
    }
    let token_size = (data.cur_pos_index() - token_start) as i32;
    data.rewind(token_size);

    env.add_saveshot_command(p_save_name);
    if str_eq_ignore_case(p_save_name, "quick") || str_eq_ignore_case(p_save_name, "autosave") {
        sv_age_save_list(p_save_name, SAVE_AGED_COUNT, fs);
    }

    sink_write_i32(out, SAVEGAME_HEADER);
    sink_write_i32(out, SAVEGAME_VERSION);
    sink_write_i32(out, data.get_cur_pos()); // без токенов
    sink_write_i32(out, data.token_count());
    sink_write_i32(out, token_size);
    let token_bytes = data.slice_abs(token_start, token_start + token_size.max(0) as usize).to_vec();
    out.write_all(&token_bytes);
    let body = data.buffer().to_vec();
    out.write_all(&body);

    sv_directory_copy(hl_path, out, fs);
    sv_save_finish(&mut data);
    1
}

pub trait GlobalHooks {
    fn reset_global_state(&mut self) {}
    fn restore_global_state(&mut self, _data: &mut SaveRestoreData) {}
}

/// SV_SaveReadHeader(source, readGlobalState) -> GAME_HEADER.
/// Потребляет из источника токены+данные; каталог после — вызывающий.
pub fn sv_save_read_header(
    source: &mut dyn ByteSource,
    read_global_state: bool,
    codec: &mut dyn FieldCodec,
    hooks: &mut dyn GlobalHooks,
) -> Option<GameHeader> {
    if src_read_i32(source) != SAVEGAME_HEADER {
        return None;
    }
    if src_read_i32(source) != SAVEGAME_VERSION {
        return None;
    }
    let size = src_read_i32(source);
    let token_count = src_read_i32(source);
    let token_size = src_read_i32(source);
    if size < 0 || token_size < 0 || token_count < 0 {
        return None;
    }
    let mut token_bytes = vec![0u8; token_size as usize];
    if token_size > 0 && !source.read_exact(&mut token_bytes) {
        return None;
    }
    let mut symbols: Vec<Option<String>> = vec![None; token_count as usize];
    if token_size > 0 {
        parse_token_symbols(&token_bytes, token_count, &mut symbols, &|_, _| true);
    }
    let mut body = vec![0u8; size as usize];
    if size > 0 && !source.read_exact(&mut body) {
        return None;
    }
    let mut all = token_bytes.clone();
    all.extend_from_slice(&body);
    let mut data = SaveRestoreData::from_buffer(all, token_bytes.len(), size);
    data.init_symbol_table(symbols);
    data.connection_count = 0;
    data.f_use_landmark = false;
    data.time = 0.0;
    if read_global_state {
        hooks.reset_global_state();
    }
    let vals = codec.read_fields(&mut data, "GameHeader", GAME_HEADER_DESC);
    let mut header = GameHeader::default();
    apply_game_header_fields(&mut header, &vals);
    if read_global_state {
        hooks.restore_global_state(&mut data);
    }
    sv_save_finish(&mut data);
    Some(header)
}

pub trait LoadGameEnv {
    fn file_exists(&self, path: &str) -> bool;
    fn open_save(&mut self, path: &str) -> Option<Box<dyn ByteSource>>;
    fn net_config(&mut self, multiplayer: bool);
    fn is_background(&self) -> bool;
    fn maxclients(&self) -> i32;
    fn shutdown(&mut self, finalmsg: bool);
    fn set_background(&mut self, v: bool);
    fn begin_loading_plaque(&mut self);
    fn stop_background_track(&mut self);
    fn clear_save_dir(&mut self);
    fn server_initialized(&self) -> bool;
    fn init_game(&mut self);
    fn set_finalmsg(&mut self, msg: &str);
    fn is_dedicated(&self) -> bool;
    fn cvar_full_set(&mut self, name: &str, value: &str);
    fn new_game(&mut self, mapname: &str, load: bool) -> bool;
}

/// SV_LoadGame(pName): clear save/*.hl?, read header + extract каталога,
/// latch cvars (не dedicated), Host_NewGame(mapName, true).
pub fn sv_load_game(
    p_name: &str,
    env: &mut dyn LoadGameEnv,
    codec: &mut dyn FieldCodec,
    global_hooks: &mut dyn GlobalHooks,
    fs: &mut dyn SaveFs,
) -> bool {
    if p_name.is_empty() {
        return false;
    }
    let name = format!("save/{}.sav", p_name);
    if !env.file_exists(&name) {
        return false;
    }
    env.net_config(false);
    if env.is_background() || env.maxclients() > 1 {
        env.shutdown(true);
    }
    env.set_background(false);
    env.begin_loading_plaque();
    env.stop_background_track();
    env.clear_save_dir();
    if !env.server_initialized() {
        env.init_game();
    }
    if !env.server_initialized() {
        return false;
    }
    let mut valid_load = false;
    let mut header = GameHeader::default();
    if let Some(mut file) = env.open_save(&name) {
        if let Some(h) = sv_save_read_header(&mut *file, true, codec, global_hooks) {
            header = h;
            sv_directory_extract(&mut *file, header.map_count, fs);
            valid_load = true;
        }
    }
    if !valid_load {
        env.set_finalmsg(&format!("Couldn't load {}.sav\n", p_name));
        env.shutdown(false);
        return false;
    }
    if !env.is_dedicated() {
        env.cvar_full_set("coop", "0");
        env.cvar_full_set("teamplay", "0");
        env.cvar_full_set("deathmatch", "0");
        env.cvar_full_set("maxplayers", "1");
    }
    env.new_game(&fixed_str(&header.map_name), true)
}

/// SV_SaveGetName(lastnum, filename): "save%03d" или "error" вне [0,999].
pub fn sv_save_get_name(lastnum: i32, filename: &mut String) {
    if lastnum < 0 || lastnum > 999 {
        *filename = "error".to_string();
        return;
    }
    *filename = format!("save{:03}", lastnum);
}

/// SV_GetLatestSave: новейший (fileTime>0) среди save/*.sav по Host_CompareFileTime.
pub fn sv_get_latest_save<F: SaveFs + ?Sized>(fs: &F) -> Option<String> {
    let files = fs.search("save/*.sav");
    let mut found = false;
    let mut newest: i32 = 0;
    let mut savename = String::new();
    for f in &files {
        let ft = fs.file_time(f);
        if ft > 0 {
            if !found || fs.compare_file_time(newest, ft) < 0 {
                newest = ft;
                savename = f.clone();
                found = true;
            }
        }
    }
    if found {
        Some(savename)
    } else {
        None
    }
}

pub trait SaveCmdEnv {
    fn valid_save(&self) -> bool;
    fn build_comment(&self) -> String;
    fn save_game_slot(&mut self, name: &str, comment: &str) -> i32;
    fn gmsg_hud_text(&self) -> i32;
    fn notify_game_saved(&mut self);
    fn msg_no_free_slots(&mut self) {}
}

/// SV_SaveGame(pName): "new" — поиск свободного saveNNN.sav.
/// В C цикл `for(n=0;n<999;n++)` и проверка `n==1000` недостижима: при
/// занятых всех слотах n==999 и продолжается запись в save999 — повторено.
pub fn sv_save_game(p_name: &str, encouraged_valid: Option<bool>, env: &mut dyn SaveCmdEnv, fs: &mut dyn SaveFs) {
    if p_name.is_empty() {
        return;
    }
    let valid = encouraged_valid.unwrap_or_else(|| env.valid_save());
    if !valid {
        return;
    }
    let mut savename = String::new();
    if str_eq_ignore_case(p_name, "new") {
        let mut n: i32 = 0;
        let mut found_free = false;
        while n < 999 {
            sv_save_get_name(n, &mut savename);
            if !fs.file_exists(&format!("save/{}.sav", savename)) {
                found_free = true;
                break;
            }
            n += 1;
        }
        if !found_free && n == 1000 {
            env.msg_no_free_slots();
            return;
        }
    } else {
        savename = p_name.chars().take(MAX_STRING).collect();
    }
    fs.free_image(&format!("save/{}.bmp", savename));
    let comment = env.build_comment();
    let truncated_comment: String = comment.chars().take(80).collect();
    env.save_game_slot(&savename, &truncated_comment);
    if !str_eq_ignore_case(p_name, "autosave") && env.gmsg_hud_text() != -1 {
        env.notify_game_saved();
    }
}

fn comment_set(out: &mut [u8; MAX_STRING], s: &str) {
    for c in out.iter_mut() { *c = 0; }
    let n = s.len().min(MAX_STRING - 1);
    out[..n].copy_from_slice(&s.as_bytes()[..n]);
}
fn comment_strncat(out: &mut [u8; MAX_STRING], s: &str, max_total: usize) {
    // Q_strncat(dst, src, count): дописать, не превышая count символов всего
    let cur = {
        let end = out.iter().position(|&c| c == 0).unwrap_or(MAX_STRING);
        end
    };
    let limit = max_total.min(MAX_STRING - 1);
    if cur >= limit {
        return;
    }
    let n = s.len().min(limit - cur);
    out[cur..cur + n].copy_from_slice(&s.as_bytes()[..n]);
    if cur + n < MAX_STRING {
        out[cur + n] = 0;
    }
}
fn comment_copy_at(out: &mut [u8; MAX_STRING], offset: usize, s: &str, max_len: usize) {
    if offset >= MAX_STRING {
        return;
    }
    let n = s.len().min(max_len).min(MAX_STRING - offset);
    out[offset..offset + n].copy_from_slice(&s.as_bytes()[..n]);
}

/// SV_GetComment(savename, comment): парсинг .sav.
pub fn sv_get_comment(
    savename: &str,
    source: Option<&mut dyn ByteSource>,
    date_string: &str, // strftime "%b%d %Y" — календарь вне чистой логики
    time_string: &str, // strftime "%H:%M"
    comment: &mut [u8; MAX_STRING],
) -> bool {
    for c in comment.iter_mut() { *c = 0; }
    let Some(src) = source else {
        comment_set(comment, "");
        return false;
    };
    if src_read_i32(src) != SAVEGAME_HEADER {
        comment_set(comment, "<corrupted>");
        return false;
    }
    let tag = src_read_i32(src);
    if tag == 0x0071 {
        comment_set(comment, "Gold Source <unsupported>");
        return false;
    }
    if tag < SAVEGAME_VERSION {
        comment_set(comment, "<old version>");
        return false;
    }
    if tag > SAVEGAME_VERSION {
        comment_set(comment, "<unknown version>");
        return false;
    }
    let size0 = src_read_i32(src);
    let token_count = src_read_i32(src);
    let token_size = src_read_i32(src);
    let size = size0.saturating_add(token_size);
    let limit: i32 = 1024 * 1024 * 32;
    if token_count <= 0 || token_count > limit {
        comment_set(comment, "<corrupted>");
        return false;
    }
    if token_size <= 0 || token_size > limit {
        comment_set(comment, "<corrupted>");
        return false;
    }
    if size < 0 {
        comment_set(comment, "<corrupted>");
        return false;
    }
    let mut data = vec![0u8; size as usize];
    if !src.read_exact(&mut data) {
        comment_set(comment, "<corrupted>");
        return false;
    }
    // token table
    let mut tokens: Vec<Option<String>> = Vec::with_capacity(token_count as usize);
    let mut p: usize = 0;
    for _ in 0..token_count {
        if p >= data.len() {
            comment_set(comment, "<corrupted>");
            return false;
        }
        if data[p] != 0 {
            let end = match data[p..].iter().position(|&c| c == 0) {
                Some(off) => p + off,
                None => {
                    comment_set(comment, "<corrupted>");
                    return false;
                }
            };
            tokens.push(Some(String::from_utf8_lossy(&data[p..end]).into_owned()));
            p = end + 1;
        } else {
            tokens.push(None);
            p += 1;
        }
    }
    // GameHeader record: short size, short name idx
    let Some(n_field_size) = read_i16_le(&data, p) else {
        comment_set(comment, "<corrupted>");
        return false;
    };
    p += 2;
    let Some(name_idx) = read_i16_le(&data, p) else {
        comment_set(comment, "<corrupted>");
        return false;
    };
    let field_name = tokens.get(name_idx.max(0) as usize).cloned().flatten().unwrap_or_default();
    if !str_eq_ignore_case(&field_name, "GameHeader") {
        comment_set(comment, "<missing GameHeader>");
        return false;
    }
    p += 2;
    // C: nNumberOfFields = (int)*pData; pData += nFieldSize;
    // count — int (WriteInt в WriteFields, младший байт и есть (int)*pData),
    // nFieldSize = первый short записи = 4: пропуск ровно int count, дальше
    // поля. Граница проверяется только от OOB, которого в C нет (UB на битом
    // файле) — на валидном файле поведение совпадает с C.
    let n_fields = read_u8_from(&data, p) as i32;
    p += n_field_size.max(0) as usize;
    if p > data.len() {
        comment_set(comment, "<corrupted>");
        return false;
    }
    let mut desc = String::new();
    let mut map_name = String::new();
    for _ in 0..n_fields.max(0) {
        let Some(fsize) = read_i16_le(&data, p) else {
            comment_set(comment, "<corrupted>");
            return false;
        };
        p += 2;
        let Some(fidx) = read_i16_le(&data, p) else {
            comment_set(comment, "<corrupted>");
            return false;
        };
        p += 2;
        let fname = tokens.get(fidx.max(0) as usize).cloned().flatten().unwrap_or_default();
        let fsize_u = fsize.max(0) as usize;
        if p + fsize_u > data.len() {
            comment_set(comment, "<corrupted>");
            return false;
        }
        let payload = &data[p..p + fsize_u];
        if str_eq_ignore_case(&fname, "comment") {
            desc = fixed_str(payload);
        } else if str_eq_ignore_case(&fname, "mapName") {
            map_name = fixed_str(payload);
        }
        p += fsize_u;
    }
    if !map_name.is_empty() && !desc.is_empty() {
        if savename.contains("quick") {
            comment_strncat(comment, "[quick]", CS_SIZE);
        } else if savename.contains("autosave") {
            comment_strncat(comment, "[autosave]", CS_SIZE);
        }
        comment_strncat(comment, &desc, CS_SIZE);
        comment_copy_at(comment, CS_SIZE, date_string, CS_TIME);
        comment_copy_at(comment, CS_SIZE + CS_TIME, time_string, CS_TIME);
        let second: String = desc.chars().skip(CS_SIZE).take(CS_SIZE).collect();
        comment_copy_at(comment, CS_SIZE + CS_TIME * 2, &second, CS_SIZE);
        return true;
    }
    comment_set(comment, "<unknown version>");
    false
}

// ---------------------------------------------------------------------------
// Тесты
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn headers_magic() {
        let mut mf = MemoryFile::default();
        sink_write_i32(&mut mf, SAVEFILE_HEADER);
        assert_eq!(&mf.data[..4], b"VALV");
        let mut mf2 = MemoryFile::default();
        sink_write_i32(&mut mf2, SAVEGAME_HEADER);
        assert_eq!(&mf2.data[..4], b"JSAV");
    }

    #[test]
    fn saverestore_buffer_ops() {
        let mut d = SaveRestoreData::new(16);
        assert!(d.write(b"hello"));
        assert_eq!(d.get_cur_pos(), 5);
        assert!(!d.write(&[0u8; 12])); // overflow: size=bufferSize
        assert_eq!(d.get_cur_pos(), 16);
        let mut d2 = SaveRestoreData::new(16);
        assert!(d2.write(b"0123456789"));
        assert!(d2.seek(4));
        let mut out = [0u8; 3];
        assert!(d2.read(&mut out));
        assert_eq!(&out, b"456");
        assert!(!d2.seek(16)); // >= bufferSize
        d2.rewind(2);
        assert_eq!(d2.get_cur_pos(), 5);
        d2.rebase();
        assert_eq!(d2.get_cur_pos(), 0);
        assert_eq!(d2.buffer_size, 16 - 5);
    }

    #[test]
    fn symbols_define_and_bad() {
        let mut d = SaveRestoreData::new(64);
        d.init_symbol_table(vec![None; 4]);
        assert!(d.define_symbol("foo", 2));
        assert!(!d.define_symbol("bar", 2));
        assert_eq!(d.string_from_symbol(2), "foo");
        assert_eq!(d.string_from_symbol(99), "<<bad string>>");
        assert_eq!(d.define_symbol_auto("foo"), 2);
        let n = d.define_symbol_auto("newtok");
        assert_eq!(n, 4);
    }

    #[test]
    fn entity_patch_roundtrip() {
        let mut d = SaveRestoreData::new(64);
        let mut t = vec![EntityTable::default(); 3];
        t[1].flags = FENTTABLE_REMOVED;
        t[2].flags = FENTTABLE_REMOVED | 0x10;
        d.init_entity_table(t);
        assert_eq!(d.table[2].pent, 2);
        let mut mf = MemoryFile::default();
        sv_entity_patch_write(&d, &mut mf);
        let mut d2 = SaveRestoreData::new(64);
        d2.init_entity_table(vec![EntityTable::default(); 3]);
        let mut src = MemoryFile::new(mf.data.clone());
        sv_entity_patch_read(&mut d2, &mut src);
        assert_eq!(d2.table[0].flags, 0);
        assert_eq!(d2.table[1].flags, FENTTABLE_REMOVED);
        assert_eq!(d2.table[2].flags, FENTTABLE_REMOVED);
    }

    #[test]
    fn field_codec_game_header_roundtrip_and_get_comment() {
        let mut data = SaveRestoreData::new(4096);
        data.init_symbol_table(vec![None; 16]);
        let mut gh = GameHeader::default();
        copy_fixed(&mut gh.map_name, "test_map");
        copy_fixed(&mut gh.comment, "hi there");
        gh.map_count = 2;
        let mut codec = StandardFieldCodec;
        codec.write_fields(&mut data, "GameHeader", GAME_HEADER_DESC, &game_header_fields(&gh));
        let body = data.buffer().to_vec();
        let tokens = data.tokens.clone();
        // собрать .sav как SV_SaveGameSlot: JSAV ver size tokenCount tokenSize tokens body
        let mut token_bytes: Vec<u8> = Vec::new();
        for t in tokens.iter() {
            token_bytes.extend_from_slice(t.as_deref().unwrap_or("").as_bytes());
            token_bytes.push(0);
        }
        let mut file = MemoryFile::default();
        sink_write_i32(&mut file, SAVEGAME_HEADER);
        sink_write_i32(&mut file, SAVEGAME_VERSION);
        sink_write_i32(&mut file, body.len() as i32);
        sink_write_i32(&mut file, tokens.len() as i32);
        sink_write_i32(&mut file, token_bytes.len() as i32);
        file.write_all(&token_bytes);
        file.write_all(&body);
        let mut src = MemoryFile::new(file.data.clone());
        let mut comment = [0u8; MAX_STRING];
        let ok = sv_get_comment("save/quick00.sav", Some(&mut src), "Dec12 2026", "10:20", &mut comment);
        assert!(ok, "comment={}", fixed_str(&comment));
        assert!(fixed_str(&comment).starts_with("[quick]hi there"));
        assert_eq!(fixed_str(&comment[64..80].to_vec()), "Dec12 2026");
        // read_fields обратно
        let mut d2 = SaveRestoreData::new(4096);
        d2.init_symbol_table(tokens);
        assert!(d2.write(&body));
        assert!(d2.seek(0));
        let vals = codec.read_fields(&mut d2, "GameHeader", GAME_HEADER_DESC);
        let mut gh2 = GameHeader::default();
        apply_game_header_fields(&mut gh2, &vals);
        assert_eq!(gh2, gh);
    }

    #[test]
    fn get_comment_corrupt_version() {
        let mut file = MemoryFile::default();
        sink_write_i32(&mut file, SAVEGAME_HEADER);
        sink_write_i32(&mut file, 0x71);
        let mut src = MemoryFile::new(file.data.clone());
        let mut comment = [0u8; MAX_STRING];
        assert!(!sv_get_comment("x.sav", Some(&mut src), "", "", &mut comment));
        assert_eq!(fixed_str(&comment), "Gold Source <unsupported>");
    }

    #[test]
    fn save_load_hl1_roundtrip() {
        // собирается через sv_save_game_state с fake save_entity
        let globals = SaveGlobalsEnv {
            skill_level: 2, time: 12.5, sky_name: "desert".into(), map_name: "mymap".into(),
            lightstyles: vec![LightStyleInput { index: 3, pattern: "abc".into(), time: 1.25 }],
            sky_color: [1, 2, 3], sky_vec: [0.1, 0.2, 0.3], sky_dir: [0.0, 0.0, 1.0],
            sky_angle: 45.0, sky_speed: 2.0, viewentity: 1, serverflags: 7, wateralpha: 0.5,
        };
        let save_ent = |data: &mut SaveRestoreData, e: &mut EntityTable| {
            e.location = data.get_cur_pos();
            let payload = format!("entity-{}", e.pent);
            let _ = data.write(payload.as_bytes());
            e.size = payload.len() as i32;
            e.classname = format!("cls{}", e.pent);
        };
        let params = SaveGameStateParams {
            map_name: "mymap".into(), num_entities: 2, time: 12.5,
            parms_change_level: &|_| {},
            save_entity: &save_ent,
            entity_is_client: &|i| i == 1,
        };
        let mut codec = StandardFieldCodec;
        let mut out = MemoryFile::default();
        let res = sv_save_game_state(&params, &globals, &mut codec, &mut out).unwrap();
        assert_eq!(out.data[0..4], SAVEFILE_HEADER.to_le_bytes());
        // patch: никто не removed
        assert_eq!(res.patch.len(), 4);
        // load data
        let mut src = MemoryFile::new(out.data.clone());
        let mut d = sv_load_save_data("mymap", &mut src).unwrap();
        let lights = RefCell::new(Vec::new());
        let hdr = sv_parse_save_tables(&mut d, &mut codec, true, &|idx, pat, t| {
            lights.borrow_mut().push((idx, pat.to_string(), t));
        });
        assert_eq!(fixed_str(&hdr.map_name), "mymap");
        assert_eq!(hdr.entity_count, 2);
        assert_eq!(hdr.light_style_count, 1);
        assert!((hdr.time - 12.5).abs() < 1e-6);
        assert_eq!(d.table_count, 2);
        assert_eq!(d.table[1].classname, "cls1");
        assert_eq!(d.table[1].flags & FENTTABLE_PLAYER as i32, FENTTABLE_PLAYER);
        assert_eq!(d.table[0].location,reverse_placeholder());
        fn reverse_placeholder() -> i32 { 0 }
        assert_eq!(lights.borrow().len(), 1);
        assert_eq!(lights.borrow()[0].0, 3);
        // rebase + seek по location читает payload энтити 0
        d.rebase();
        assert!(d.seek(d.table[0].location));
        let mut buf = [0u8; 8];
        assert!(d.read(&mut buf));
        assert_eq!(&buf, b"entity-0");
    }

    #[test]
    fn client_state_roundtrip() {
        let mut data = SaveRestoreData::new(64);
        data.f_use_landmark = true;
        data.vec_landmark_offset = [10.0, 0.0, 0.0];
        let mut decal = DecalList::default();
        decal.position = [15.0, 1.0, 2.0];
        copy_fixed(&mut decal.name, "blood1");
        decal.entity_index = 5;
        decal.flags = FDECAL_USE_LANDMARK as u8;
        decal.scale = 1.5;
        decal.impact_plane_normal = [0.0, 0.0, 1.0];
        let mut se = StaticEntity::default();
        copy_fixed(&mut se.model, "models/tree.mdl");
        se.origin = [1.0, 2.0, 3.0];
        se.rendermode = 2;
        se.renderamt = 128;
        let mut snd = SoundList::default();
        copy_fixed(&mut snd.name, "amb.wav");
        snd.entnum = 7;
        snd.volume = 0.5;
        let env = ClientStateEnv {
            decals: vec![decal],
            static_entities: vec![se],
            dynamic_sounds: vec![snd],
            music: Some(("a.mp3".into(), "b.mp3".into(), 1234)),
            changelevel: false,
        };
        let mut out = MemoryFile::default();
        sv_save_client_state(&data, &env, &mut out);
        let mut src = MemoryFile::new(out.data.clone());
        struct H { decals: Vec<DecalList>, statics: Vec<StaticEntity>, sounds: Vec<SoundList>, music: Vec<(String, String, i32)> }
        impl ClientHooks for H {
            fn reapply_decal(&mut self, _d: &SaveRestoreData, e: &DecalList, _a: bool) { self.decals.push(e.clone()); }
            fn create_static_entity(&mut self, e: &StaticEntity) { self.statics.push(e.clone()); }
            fn restore_sound(&mut self, e: &SoundList) { self.sounds.push(e.clone()); }
            fn music_stufftext(&mut self, c: &str, l: &str, p: i32) { self.music.push((c.into(), l.into(), p)); }
        }
        let mut h = H { decals: vec![], statics: vec![], sounds: vec![], music: vec![] };
        assert!(sv_load_client_state(&mut data, &mut src, false, &mut h));
        assert_eq!(h.decals.len(), 1);
        assert_eq!(h.decals[0].position, [15.0, 1.0, 2.0]); // landmark применился обратно
        assert!((h.decals[0].scale - 1.5).abs() < 1e-6);
        assert_eq!(h.statics.len(), 1);
        assert_eq!(h.statics[0].renderamt, 128);
        assert_eq!(h.sounds.len(), 1);
        assert_eq!(h.music.len(), 1);
        assert_eq!(h.music[0].2, 1234);
        // adjacent: static/sounds/music пропускаются
        let mut src2 = MemoryFile::new(out.data.clone());
        let mut h2 = H { decals: vec![], statics: vec![], sounds: vec![], music: vec![] };
        assert!(sv_load_client_state(&mut data, &mut src2, true, &mut h2));
        assert_eq!(h2.decals.len(), 1);
        assert_eq!(h2.statics.len(), 0);
        assert_eq!(h2.sounds.len(), 0);
    }

    #[test]
    fn restore_sound_flags_and_validation() {
        struct Sink { bytes: Vec<u8> }
        impl SoundSink for Sink {
            fn write_byte(&mut self, v: u8) { self.bytes.push(v); }
            fn write_word(&mut self, v: u16) { self.bytes.extend_from_slice(&v.to_le_bytes()); }
            fn write_vec3_coord(&mut self, v: Vec3) { for x in v { self.bytes.extend_from_slice(&x.to_le_bytes()); } }
            fn write_bytes(&mut self, d: &[u8]) { self.bytes.extend_from_slice(d); }
        }
        let mut e = SoundList::default();
        copy_fixed(&mut e.name, "!12");
        e.volume = VOL_NORM;
        e.attenuation = 0.0;
        e.pitch = PITCH_NORM;
        e.looping = 1;
        e.entnum = 3;
        let mut sink = Sink { bytes: vec![] };
        assert!(restore_sound(&e, &|_n| 42, true, &mut sink, 0, 4096));
        assert_eq!(sink.bytes[0], SVC_RESTORESOUND);
        let flags = u16::from_le_bytes([sink.bytes[1], sink.bytes[2]]);
        assert_eq!(flags as i32, SND_SENTENCE); // одно только sentence
        // attenuation вне диапазона
        let mut e2 = e.clone();
        e2.attenuation = 9.0;
        assert!(!restore_sound(&e2, &|_n| 42, true, &mut sink, 0, 4096));
        // '#' sentence +1536 -> large index
        let mut e3 = e.clone();
        copy_fixed(&mut e3.name, "#5");
        let mut sink3 = Sink { bytes: vec![] };
        assert!(restore_sound(&e3, &|_n| 0, true, &mut sink3, 0, 4096));
        let flags3 = u16::from_le_bytes([sink3.bytes[1], sink3.bytes[2]]) as i32;
        assert_ne!(flags3 & SND_SENTENCE, 0);
        assert_ne!(flags3 & SND_LARGE_INDEX, 0);
        // index word = 1541
        assert_eq!(u16::from_le_bytes([sink3.bytes[3], sink3.bytes[4]]), 1541);
    }

    #[test]
    fn entry_in_table_and_landmark() {
        let mut d = SaveRestoreData::new(0);
        d.connection_count = 2;
        copy_fixed(&mut d.level_list[0].map_name, "a");
        copy_fixed(&mut d.level_list[1].map_name, "b");
        copy_fixed(&mut d.level_list[1].landmark_name, "lm1");
        d.level_list[1].vec_landmark_origin = [1.0, 2.0, 3.0];
        assert_eq!(entry_in_table(&d, "b", -1), 1);
        assert_eq!(entry_in_table(&d, "b", 1), -1);
        assert_eq!(landmark_origin(&d, "lm1"), [1.0, 2.0, 3.0]);
        assert_eq!(landmark_origin(&d, "nope"), [0.0, 0.0, 0.0]);
    }

    #[test]
    fn save_get_name_bounds() {
        let mut s = String::new();
        sv_save_get_name(7, &mut s);
        assert_eq!(s, "save007");
        sv_save_get_name(1000, &mut s);
        assert_eq!(s, "error");
        sv_save_get_name(-1, &mut s);
        assert_eq!(s, "error");
    }

    #[test]
    fn age_list_scrolls() {
        use std::collections::HashSet;
        struct FakeFs { files: HashSet<String>, renamed: Vec<(String, String)>, deleted: Vec<String> }
        impl SaveFs for FakeFs {
            fn search(&self, _p: &str) -> Vec<String> { vec![] }
            fn delete(&mut self, p: &str) { self.deleted.push(p.into()); self.files.remove(p); }
            fn rename(&mut self, o: &str, n: &str) -> bool {
                self.renamed.push((o.into(), n.into()));
                if self.files.remove(o) { self.files.insert(n.into()); return true; }
                false
            }
            fn file_exists(&self, p: &str) -> bool { self.files.contains(p) }
            fn file_size(&self, _p: &str) -> i32 { 0 }
            fn read_file(&self, _p: &str) -> Option<Vec<u8>> { None }
            fn write_file(&mut self, p: &str, _d: &[u8]) { self.files.insert(p.into()); }
            fn file_time(&self, _p: &str) -> i32 { 0 }
        }
        let mut fs = FakeFs {
            files: ["save/quick.sav", "save/quick01.sav"].iter().map(|s| s.to_string()).collect(),
            renamed: vec![], deleted: vec![],
        };
        sv_age_save_list("quick", 1, &mut fs);
        assert!(fs.deleted.contains(&"save/quick01.sav".to_string()));
        assert_eq!(fs.renamed[0], ("save/quick.sav".to_string(), "save/quick01.sav".to_string()));
    }
}
