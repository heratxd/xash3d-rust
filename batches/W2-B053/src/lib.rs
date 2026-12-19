//! Порт `xash3d/engine/common/mod_studio.c` (1290 строк) — серверный
//! студийный (.mdl) лоадер/интерполятор: парсинг header/chunk'ов
//! (little-endian, byte-exact под дисковой layout из `studio.h`),
//! экстракция костей/последовательностей, SetupBones, hull'ы хитбоксов,
//! кэш студийных расчётов, seqgroup-подгрузка анимаций, BE-swap,
//! вычисление bounds модели.
//!
//! FS/render/GPU-зависимости оригинала вынесены в локальные минимальные
//! типы (помечены `dedup`), внешние вызовы — в трей [`ByteSource`]
//! (конкретная реализация на `std::fs` — [`FsByteSource`]) и таблицу
//! engine-колбэков [`ServerStudioApi`].

use std::fmt;
use std::path::PathBuf;

// ---------------------------------------------------------------------------
// Константы из studio.h / const.h / r_studioint.h
// ---------------------------------------------------------------------------

pub const STUDIO_VERSION: i32 = 10;
pub const IDSTUDIOHEADER: u32 = 0x5453_4449; // 'T'<<24|'S'<<16|'D'<<8|'I'
pub const IDSEQGRPHEADER: u32 = 0x5153_4449; // 'Q'<<24|'S'<<16|'D'<<8|'I'

pub const MAXSTUDIOBIANGLES: usize = 32768;
pub const MAXSTUDIOVERTS: usize = 4096;
pub const MAXSTUDIOSEQUENCES: usize = 256;
pub const MAXSTUDIOSKINS: usize = 256;
pub const MAXSTUDIOSRCBONES: usize = 512;
pub const MAXSTUDIOBONES: usize = 128;
pub const MAXSTUDIOBONES_I32: i32 = 128;
pub const MAXSTUDIOMODELS: usize = 32;
pub const MAXSTUDIOBODYPARTS: usize = 32;
pub const MAXSTUDIOGROUPS: usize = 16;
pub const MAXSTUDIOANIMATIONS: usize = 512;
pub const MAXSTUDIOMESHES: usize = 256;
pub const MAXSTUDIOEVENTS: usize = 1024;
pub const MAXSTUDIOPIVOTS: usize = 256;
pub const MAXSTUDIOBLENDS: usize = 16;
pub const MAXSTUDIOCONTROLLERS: usize = 8;
pub const MAXSTUDIOATTACHMENTS: usize = 4;

pub const STUDIO_X: i32 = 0x0001;
pub const STUDIO_Y: i32 = 0x0002;
pub const STUDIO_Z: i32 = 0x0004;
pub const STUDIO_XR: i32 = 0x0008;
pub const STUDIO_YR: i32 = 0x0010;
pub const STUDIO_ZR: i32 = 0x0020;
pub const STUDIO_TYPES: i32 = 0x7FFF;
pub const STUDIO_RLOOP: i32 = 0x8000;
pub const STUDIO_MOUTH: i32 = 4;
pub const STUDIO_LOOPING: i32 = 0x0001;

pub const CONTENTS_EMPTY: i32 = -1;
pub const CONTENTS_SOLID: i32 = -2;

pub const SV_BLENDING_INTERFACE_VERSION: i32 = 1;

pub const STUDIO_CACHESIZE: usize = 16;
pub const STUDIO_CACHEMASK: usize = STUDIO_CACHESIZE - 1;

/// PITCH/YAW/ROLL индексы (mathlib.h).
pub const PITCH: usize = 0;
pub const YAW: usize = 1;
pub const ROLL: usize = 2;

// Дисковые размеры структур (studio.h, LE164; seqgroup — дисковая разметка
// label[32]+name[64]+data i32 = 100: 64-битный in-memory `cache_user_t*`
// оригинала (104 байта) — хак заголовка, в файле лежит именно 100).
pub const STUDIOHDR_SIZE: usize = 244;
pub const SEQ_HDR_SIZE: usize = 76;
pub const BONE_SIZE: usize = 112;
pub const BONE_CONTROLLER_SIZE: usize = 24;
pub const BBOX_SIZE: usize = 32;
pub const SEQGROUP_SIZE: usize = 100;
pub const SEQDESC_SIZE: usize = 172;
pub const PIVOT_SIZE: usize = 20;
pub const ATTACHMENT_SIZE: usize = 88;
pub const ANIM_SIZE: usize = 12; // mstudioanim_t { u16 offset[6] }
pub const BODY_PART_SIZE: usize = 76;
pub const TEXTURE_SIZE: usize = 80;
pub const SUBMODEL_SIZE: usize = 116;
pub const MESH_SIZE: usize = 20;

// ---------------------------------------------------------------------------
// Базовые типы (dedup: минимальные локальные заменители engine-типов)
// ---------------------------------------------------------------------------

pub type Vec3 = [f32; 3];
pub type Vec4 = [f32; 4];
pub type Matrix3x4 = [[f32; 4]; 3];

pub const MATRIX3X4_IDENTITY: Matrix3x4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
];

/// dedup: подмножество `mplane_t`, используемое только в mod_studio.c.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Plane {
    pub type_: i32,
    pub dist: f32,
    pub normal: Vec3,
    pub signbits: i32,
}

/// dedup: `dclipnode_t`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClipNode {
    pub planenum: i32,
    pub children: [i32; 2],
}

/// dedup: `hull_t` без указателей (сдвиги в массивы planes/clipnodes контекста).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hull {
    pub plane_offset: usize,
    pub clipnode_offset: usize,
    pub firstclipnode: i32,
    pub lastclipnode: i32,
}

impl Default for Hull {
    fn default() -> Self {
        Hull {
            plane_offset: usize::MAX,
            clipnode_offset: 0,
            firstclipnode: 0,
            lastclipnode: 0,
        }
    }
}

/// dedup: `model_t*` оригинала заменён на идентификатор модели.
pub type ModelId = u32;

/// dedup: подмножество `edict_t`/entvars, нужное Mod_StudioGetAttachment /
/// Mod_GetBonePosition / HullForStudio (pEdict в C там фактически не нужен,
/// кроме проверки gamestate).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EntState {
    pub gamestate: i32,
    pub frame: f32,
    pub sequence: i32,
    pub angles: Vec3,
    pub origin: Vec3,
    pub controller: [u8; 4],
    pub blending: [u8; 2],
}

/// dedup: cvar/host-окружение оригинала (sv_skipshield, mod_studiocache,
/// host.features & ENGINE_COMPENSATE_QUAKE_BUG).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HullOptions {
    /// sv_skipshield: 1 — скип только при gamestate==1, 2 — всегда.
    pub skip_shield_mode: i32,
    pub has_edict: bool,
    pub edict_gamestate: i32,
    /// mod_studiocache.
    pub use_cache: bool,
    /// host.features & ENGINE_COMPENSATE_QUAKE_BUG.
    pub compensate_quake_bug: bool,
}

impl Default for HullOptions {
    fn default() -> Self {
        HullOptions {
            skip_shield_mode: 0,
            has_edict: false,
            edict_gamestate: 0,
            use_cache: true,
            compensate_quake_bug: false,
        }
    }
}

/// dedup: источник байтов вместо FS_LoadFile/env-окружения движка.
pub trait ByteSource {
    fn load_file(&self, path: &str) -> Result<Vec<u8>, StudioError>;
}

/// Конкретная FS-реализация [`ByteSource`] на `std::fs` (C: `FS_LoadFile`):
/// читает файл `root/path` с диска, ошибка чтения —
/// [`StudioError::LoadFailed`]. Пустой `root` — относительный путь от cwd
/// (абсолютный `path` `Path::join` подставляет как есть).
#[derive(Clone, Debug, Default)]
pub struct FsByteSource {
    pub root: PathBuf,
}

impl FsByteSource {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
        }
    }

    /// Источник относительных путей от текущей директории процесса.
    pub fn from_current_dir() -> Self {
        Self::default()
    }
}

impl ByteSource for FsByteSource {
    fn load_file(&self, path: &str) -> Result<Vec<u8>, StudioError> {
        std::fs::read(self.root.join(path))
            .map_err(|_| StudioError::LoadFailed(path.to_string()))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum StudioError {
    UnexpectedEof { offset: usize, need: usize, len: usize },
    BadIdent(u32),
    BadSeqGroupIdent(u32),
    LoadFailed(String),
    IndexOutOfRange { index: i32, count: i32 },
    InvalidCount { field: &'static str, count: i32 },
    NotAStudioModel,
}

impl fmt::Display for StudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StudioError::UnexpectedEof { offset, need, len } => {
                write!(f, "unexpected eof at {offset} (need {need}, len {len})")
            }
            StudioError::BadIdent(v) => write!(f, "bad studio ident {v:#010x}"),
            StudioError::BadSeqGroupIdent(v) => write!(f, "bad seqgroup ident {v:#010x}"),
            StudioError::LoadFailed(p) => write!(f, "can't load {p}"),
            StudioError::IndexOutOfRange { index, count } => {
                write!(f, "index {index} out of range (count {count})")
            }
            StudioError::InvalidCount { field, count } => {
                write!(f, "invalid count {field}={count}")
            }
            StudioError::NotAStudioModel => write!(f, "not a studio model"),
        }
    }
}

impl std::error::Error for StudioError {}

// ---------------------------------------------------------------------------
// Низкоуровневое LE-чтение (byte-exact)
// ---------------------------------------------------------------------------

fn slice_at<'a>(buf: &'a [u8], off: usize, len: usize) -> Result<&'a [u8], StudioError> {
    let end = off.checked_add(len).ok_or(StudioError::UnexpectedEof {
        offset: off,
        need: len,
        len: buf.len(),
    })?;
    buf.get(off..end).ok_or(StudioError::UnexpectedEof {
        offset: off,
        need: len,
        len: buf.len(),
    })
}

pub fn read_u16_le(buf: &[u8], off: usize) -> Result<u16, StudioError> {
    let b = slice_at(buf, off, 2)?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}

pub fn read_i16_le(buf: &[u8], off: usize) -> Result<i16, StudioError> {
    Ok(read_u16_le(buf, off)? as i16)
}

pub fn read_u32_le(buf: &[u8], off: usize) -> Result<u32, StudioError> {
    let b = slice_at(buf, off, 4)?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

pub fn read_i32_le(buf: &[u8], off: usize) -> Result<i32, StudioError> {
    Ok(read_u32_le(buf, off)? as i32)
}

pub fn read_f32_le(buf: &[u8], off: usize) -> Result<f32, StudioError> {
    Ok(f32::from_bits(read_u32_le(buf, off)?))
}

fn read_be_u16(buf: &[u8], off: usize) -> Result<u16, StudioError> {
    let b = slice_at(buf, off, 2)?;
    Ok(u16::from_be_bytes([b[0], b[1]]))
}

fn read_vec3(buf: &[u8], off: usize) -> Result<Vec3, StudioError> {
    Ok([
        read_f32_le(buf, off)?,
        read_f32_le(buf, off + 4)?,
        read_f32_le(buf, off + 8)?,
    ])
}

fn fixed_str(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

fn read_fixed_str(buf: &[u8], off: usize, len: usize) -> Result<String, StudioError> {
    Ok(fixed_str(slice_at(buf, off, len)?))
}

fn checked_count(field: &'static str, count: i32) -> Result<usize, StudioError> {
    if count < 0 {
        return Err(StudioError::InvalidCount { field, count });
    }
    Ok(count as usize)
}

fn elem_offset(base: i32, idx: usize, size: usize) -> Result<usize, StudioError> {
    if base < 0 {
        return Err(StudioError::IndexOutOfRange {
            index: base,
            count: 0,
        });
    }
    Ok(base as usize + idx * size)
}

// ---------------------------------------------------------------------------
// Разобранные структуры (studio.h)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StudioHdr {
    pub ident: i32,
    pub version: i32,
    pub name: String,
    pub length: i32,
    pub eyeposition: Vec3,
    pub min: Vec3,
    pub max: Vec3,
    pub bbmin: Vec3,
    pub bbmax: Vec3,
    pub flags: i32,
    pub numbones: i32,
    pub boneindex: i32,
    pub numbonecontrollers: i32,
    pub bonecontrollerindex: i32,
    pub numhitboxes: i32,
    pub hitboxindex: i32,
    pub numseq: i32,
    pub seqindex: i32,
    pub numseqgroups: i32,
    pub seqgroupindex: i32,
    pub numtextures: i32,
    pub textureindex: i32,
    pub texturedataindex: i32,
    pub numskinref: i32,
    pub numskinfamilies: i32,
    pub skinindex: i32,
    pub numbodyparts: i32,
    pub bodypartindex: i32,
    pub numattachments: i32,
    pub attachmentindex: i32,
    pub soundtable: i32,
    pub soundindex: i32,
    pub soundgroups: i32,
    pub soundgroupindex: i32,
    pub numtransitions: i32,
    pub transitionindex: i32,
}

/// Заголовок demand-loaded seqgroup-файла (`studioseqhdr_t`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeqHdr {
    pub id: i32,
    pub version: i32,
    pub name: String,
    pub length: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bone {
    pub name: String,
    pub parent: i32,
    pub flags: i32,
    pub bonecontroller: [i32; 6],
    pub value: [f32; 6],
    pub scale: [f32; 6],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoneController {
    pub bone: i32,
    pub type_: i32,
    pub start: f32,
    pub end: f32,
    pub rest: i32,
    pub index: i32,
}

/// `mstudiobbox_t` (хитбокс).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hitbox {
    pub bone: i32,
    pub group: i32,
    pub bbmin: Vec3,
    pub bbmax: Vec3,
}

/// Дисковая запись seqgroup (`mstudioseqgroup_t`, 100 байт).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeqGroup {
    pub label: String,
    pub name: String,
    pub data: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pivot {
    pub org: Vec3,
    pub start: i32,
    pub end: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeqDesc {
    pub label: String,
    pub fps: f32,
    pub flags: i32,
    pub activity: i32,
    pub actweight: i32,
    pub numevents: i32,
    pub eventindex: i32,
    pub numframes: i32,
    pub numpivots: i32,
    pub pivotindex: i32,
    pub motiontype: i32,
    pub motionbone: i32,
    pub linearmovement: Vec3,
    pub automoveposindex: i32,
    pub automoveangleindex: i32,
    pub bbmin: Vec3,
    pub bbmax: Vec3,
    pub numblends: i32,
    pub animindex: i32,
    pub blendtype: [i32; 2],
    pub blendstart: [f32; 2],
    pub blendend: [f32; 2],
    pub blendparent: i32,
    pub seqgroup: i32,
    pub entrynode: i32,
    pub exitnode: i32,
    pub nodeflags: i32,
    pub nextseq: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attachment {
    pub name: String,
    pub type_: i32,
    pub bone: i32,
    pub org: Vec3,
    pub vectors: [Vec3; 3],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BodyPart {
    pub name: String,
    pub nummodels: i32,
    pub base: i32,
    pub modelindex: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Texture {
    pub name: String,
    pub flags: u32,
    pub width: i32,
    pub height: i32,
    pub index: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SubModel {
    pub name: String,
    pub type_: i32,
    pub boundingradius: f32,
    pub nummesh: i32,
    pub meshindex: i32,
    pub numverts: i32,
    pub vertinfoindex: i32,
    pub vertindex: i32,
    pub numnorms: i32,
    pub norminfoindex: i32,
    pub normindex: i32,
    pub numgroups: i32,
    pub groupindex: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mesh {
    pub numtris: i32,
    pub triindex: i32,
    pub skinref: i32,
    pub numnorms: i32,
    pub normindex: i32,
}

// ---------------------------------------------------------------------------
// Парсеры отдельных структур (byte-exact LE, offsets из studio.h)
// ---------------------------------------------------------------------------

pub fn parse_header(buf: &[u8]) -> Result<StudioHdr, StudioError> {
    slice_at(buf, 0, STUDIOHDR_SIZE)?;
    let mut o = 0usize;
    let mut i32f = |buf: &[u8], o: &mut usize| -> Result<i32, StudioError> {
        let v = read_i32_le(buf, *o)?;
        *o += 4;
        Ok(v)
    };
    let ident = i32f(buf, &mut o)?;
    let version = i32f(buf, &mut o)?;
    let name = read_fixed_str(buf, o, 64)?;
    o += 64;
    let length = i32f(buf, &mut o)?;
    let eyeposition = read_vec3(buf, o)?;
    o += 12;
    let min = read_vec3(buf, o)?;
    o += 12;
    let max = read_vec3(buf, o)?;
    o += 12;
    let bbmin = read_vec3(buf, o)?;
    o += 12;
    let bbmax = read_vec3(buf, o)?;
    o += 12;
    let flags = i32f(buf, &mut o)?;
    let numbones = i32f(buf, &mut o)?;
    let boneindex = i32f(buf, &mut o)?;
    let numbonecontrollers = i32f(buf, &mut o)?;
    let bonecontrollerindex = i32f(buf, &mut o)?;
    let numhitboxes = i32f(buf, &mut o)?;
    let hitboxindex = i32f(buf, &mut o)?;
    let numseq = i32f(buf, &mut o)?;
    let seqindex = i32f(buf, &mut o)?;
    let numseqgroups = i32f(buf, &mut o)?;
    let seqgroupindex = i32f(buf, &mut o)?;
    let numtextures = i32f(buf, &mut o)?;
    let textureindex = i32f(buf, &mut o)?;
    let texturedataindex = i32f(buf, &mut o)?;
    let numskinref = i32f(buf, &mut o)?;
    let numskinfamilies = i32f(buf, &mut o)?;
    let skinindex = i32f(buf, &mut o)?;
    let numbodyparts = i32f(buf, &mut o)?;
    let bodypartindex = i32f(buf, &mut o)?;
    let numattachments = i32f(buf, &mut o)?;
    let attachmentindex = i32f(buf, &mut o)?;
    let soundtable = i32f(buf, &mut o)?;
    let soundindex = i32f(buf, &mut o)?;
    let soundgroups = i32f(buf, &mut o)?;
    let soundgroupindex = i32f(buf, &mut o)?;
    let numtransitions = i32f(buf, &mut o)?;
    let transitionindex = i32f(buf, &mut o)?;
    debug_assert_eq!(o, STUDIOHDR_SIZE);
    Ok(StudioHdr {
        ident,
        version,
        name,
        length,
        eyeposition,
        min,
        max,
        bbmin,
        bbmax,
        flags,
        numbones,
        boneindex,
        numbonecontrollers,
        bonecontrollerindex,
        numhitboxes,
        hitboxindex,
        numseq,
        seqindex,
        numseqgroups,
        seqgroupindex,
        numtextures,
        textureindex,
        texturedataindex,
        numskinref,
        numskinfamilies,
        skinindex,
        numbodyparts,
        bodypartindex,
        numattachments,
        attachmentindex,
        soundtable,
        soundindex,
        soundgroups,
        soundgroupindex,
        numtransitions,
        transitionindex,
    })
}

pub fn parse_seq_hdr(buf: &[u8], off: usize) -> Result<SeqHdr, StudioError> {
    Ok(SeqHdr {
        id: read_i32_le(buf, off)?,
        version: read_i32_le(buf, off + 4)?,
        name: read_fixed_str(buf, off + 8, 64)?,
        length: read_i32_le(buf, off + 72)?,
    })
}

pub fn parse_bone(buf: &[u8], off: usize) -> Result<Bone, StudioError> {
    slice_at(buf, off, BONE_SIZE)?;
    let mut bc = [0i32; 6];
    let mut val = [0f32; 6];
    let mut sc = [0f32; 6];
    for i in 0..6 {
        bc[i] = read_i32_le(buf, off + 40 + i * 4)?;
        val[i] = read_f32_le(buf, off + 64 + i * 4)?;
        sc[i] = read_f32_le(buf, off + 88 + i * 4)?;
    }
    Ok(Bone {
        name: read_fixed_str(buf, off, 32)?,
        parent: read_i32_le(buf, off + 32)?,
        flags: read_i32_le(buf, off + 36)?,
        bonecontroller: bc,
        value: val,
        scale: sc,
    })
}

pub fn parse_bone_controller(buf: &[u8], off: usize) -> Result<BoneController, StudioError> {
    Ok(BoneController {
        bone: read_i32_le(buf, off)?,
        type_: read_i32_le(buf, off + 4)?,
        start: read_f32_le(buf, off + 8)?,
        end: read_f32_le(buf, off + 12)?,
        rest: read_i32_le(buf, off + 16)?,
        index: read_i32_le(buf, off + 20)?,
    })
}

pub fn parse_hitbox(buf: &[u8], off: usize) -> Result<Hitbox, StudioError> {
    Ok(Hitbox {
        bone: read_i32_le(buf, off)?,
        group: read_i32_le(buf, off + 4)?,
        bbmin: read_vec3(buf, off + 8)?,
        bbmax: read_vec3(buf, off + 20)?,
    })
}

pub fn parse_seq_group(buf: &[u8], off: usize) -> Result<SeqGroup, StudioError> {
    Ok(SeqGroup {
        label: read_fixed_str(buf, off, 32)?,
        name: read_fixed_str(buf, off + 32, 64)?,
        data: read_i32_le(buf, off + 96)?,
    })
}

pub fn parse_pivot(buf: &[u8], off: usize) -> Result<Pivot, StudioError> {
    Ok(Pivot {
        org: read_vec3(buf, off)?,
        start: read_i32_le(buf, off + 12)?,
        end: read_i32_le(buf, off + 16)?,
    })
}

pub fn parse_seq_desc(buf: &[u8], off: usize) -> Result<SeqDesc, StudioError> {
    slice_at(buf, off, SEQDESC_SIZE)?;
    Ok(SeqDesc {
        label: read_fixed_str(buf, off, 32)?,
        fps: read_f32_le(buf, off + 32)?,
        flags: read_i32_le(buf, off + 36)?,
        activity: read_i32_le(buf, off + 40)?,
        actweight: read_i32_le(buf, off + 44)?,
        numevents: read_i32_le(buf, off + 48)?,
        eventindex: read_i32_le(buf, off + 52)?,
        numframes: read_i32_le(buf, off + 56)?,
        numpivots: read_i32_le(buf, off + 60)?,
        pivotindex: read_i32_le(buf, off + 64)?,
        motiontype: read_i32_le(buf, off + 68)?,
        motionbone: read_i32_le(buf, off + 72)?,
        linearmovement: read_vec3(buf, off + 76)?,
        automoveposindex: read_i32_le(buf, off + 88)?,
        automoveangleindex: read_i32_le(buf, off + 92)?,
        bbmin: read_vec3(buf, off + 96)?,
        bbmax: read_vec3(buf, off + 108)?,
        numblends: read_i32_le(buf, off + 120)?,
        animindex: read_i32_le(buf, off + 124)?,
        blendtype: [read_i32_le(buf, off + 128)?, read_i32_le(buf, off + 132)?],
        blendstart: [read_f32_le(buf, off + 136)?, read_f32_le(buf, off + 140)?],
        blendend: [read_f32_le(buf, off + 144)?, read_f32_le(buf, off + 148)?],
        blendparent: read_i32_le(buf, off + 152)?,
        seqgroup: read_i32_le(buf, off + 156)?,
        entrynode: read_i32_le(buf, off + 160)?,
        exitnode: read_i32_le(buf, off + 164)?,
        nodeflags: read_i32_le(buf, off + 168)?,
        nextseq: read_i32_le(buf, off + 172 - 4)?,
    })
}

pub fn parse_attachment(buf: &[u8], off: usize) -> Result<Attachment, StudioError> {
    slice_at(buf, off, ATTACHMENT_SIZE)?;
    Ok(Attachment {
        name: read_fixed_str(buf, off, 32)?,
        type_: read_i32_le(buf, off + 32)?,
        bone: read_i32_le(buf, off + 36)?,
        org: read_vec3(buf, off + 40)?,
        vectors: [
            read_vec3(buf, off + 52)?,
            read_vec3(buf, off + 64)?,
            read_vec3(buf, off + 76)?,
        ],
    })
}

pub fn parse_body_part(buf: &[u8], off: usize) -> Result<BodyPart, StudioError> {
    Ok(BodyPart {
        name: read_fixed_str(buf, off, 64)?,
        nummodels: read_i32_le(buf, off + 64)?,
        base: read_i32_le(buf, off + 68)?,
        modelindex: read_i32_le(buf, off + 72)?,
    })
}

pub fn parse_texture(buf: &[u8], off: usize) -> Result<Texture, StudioError> {
    Ok(Texture {
        name: read_fixed_str(buf, off, 64)?,
        flags: read_u32_le(buf, off + 64)?,
        width: read_i32_le(buf, off + 68)?,
        height: read_i32_le(buf, off + 72)?,
        index: read_i32_le(buf, off + 76)?,
    })
}

pub fn parse_sub_model(buf: &[u8], off: usize) -> Result<SubModel, StudioError> {
    slice_at(buf, off, SUBMODEL_SIZE)?;
    Ok(SubModel {
        name: read_fixed_str(buf, off, 64)?,
        type_: read_i32_le(buf, off + 64)?,
        boundingradius: read_f32_le(buf, off + 68)?,
        nummesh: read_i32_le(buf, off + 72)?,
        meshindex: read_i32_le(buf, off + 76)?,
        numverts: read_i32_le(buf, off + 80)?,
        vertinfoindex: read_i32_le(buf, off + 84)?,
        vertindex: read_i32_le(buf, off + 88)?,
        numnorms: read_i32_le(buf, off + 92)?,
        norminfoindex: read_i32_le(buf, off + 96)?,
        normindex: read_i32_le(buf, off + 100)?,
        numgroups: read_i32_le(buf, off + 104)?,
        groupindex: read_i32_le(buf, off + 108)?,
    })
}

pub fn parse_mesh(buf: &[u8], off: usize) -> Result<Mesh, StudioError> {
    Ok(Mesh {
        numtris: read_i32_le(buf, off)?,
        triindex: read_i32_le(buf, off + 4)?,
        skinref: read_i32_le(buf, off + 8)?,
        numnorms: read_i32_le(buf, off + 12)?,
        normindex: read_i32_le(buf, off + 16)?,
    })
}

/// `mstudioanim_t`: 6 u16-смещений относительно начала этой записи.
pub fn parse_anim_offsets(buf: &[u8], off: usize) -> Result<[u16; 6], StudioError> {
    let mut out = [0u16; 6];
    for i in 0..6 {
        out[i] = read_u16_le(buf, off + i * 2)?;
    }
    Ok(out)
}

fn parse_array<T, F>(
    buf: &[u8],
    index: i32,
    count: i32,
    field: &'static str,
    size: usize,
    f: F,
) -> Result<Vec<T>, StudioError>
where
    F: Fn(&[u8], usize) -> Result<T, StudioError>,
{
    let n = checked_count(field, count)?;
    if n == 0 {
        return Ok(Vec::new());
    }
    let base = elem_offset(index, 0, size)?;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        out.push(f(buf, base + i * size)?);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// StudioModel: разобранный .mdl + кэш seqgroup-буферов (model->submodels)
// ---------------------------------------------------------------------------

pub struct StudioModel {
    pub hdr: StudioHdr,
    /// Сырой буфер модели (источник для animvalues/вершин/три-команд).
    pub data: Vec<u8>,
    /// Путь модели (model_t::name в C) — база для seqgroup-файлов.
    pub file_name: String,
    pub bones: Vec<Bone>,
    pub bone_controllers: Vec<BoneController>,
    pub hitboxes: Vec<Hitbox>,
    pub seqs: Vec<SeqDesc>,
    pub seq_groups: Vec<SeqGroup>,
    pub attachments: Vec<Attachment>,
    pub body_parts: Vec<BodyPart>,
    pub textures: Vec<Texture>,
    /// paSequences[MAXSTUDIOGROUPS] в C.
    pub seq_group_cache: Vec<Option<Vec<u8>>>,
}

impl StudioModel {
    pub fn parse(data: Vec<u8>) -> Result<Self, StudioError> {
        Self::parse_with_name(data, String::new())
    }

    pub fn parse_with_name(data: Vec<u8>, file_name: String) -> Result<Self, StudioError> {
        let hdr = parse_header(&data)?;
        if hdr.ident as u32 != IDSTUDIOHEADER {
            return Err(StudioError::BadIdent(hdr.ident as u32));
        }
        let bones = parse_array(&data, hdr.boneindex, hdr.numbones, "numbones", BONE_SIZE, parse_bone)?;
        let bone_controllers = parse_array(
            &data,
            hdr.bonecontrollerindex,
            hdr.numbonecontrollers,
            "numbonecontrollers",
            BONE_CONTROLLER_SIZE,
            parse_bone_controller,
        )?;
        let hitboxes = parse_array(
            &data,
            hdr.hitboxindex,
            hdr.numhitboxes,
            "numhitboxes",
            BBOX_SIZE,
            parse_hitbox,
        )?;
        let seqs = parse_array(&data, hdr.seqindex, hdr.numseq, "numseq", SEQDESC_SIZE, parse_seq_desc)?;
        let seq_groups = parse_array(
            &data,
            hdr.seqgroupindex,
            hdr.numseqgroups,
            "numseqgroups",
            SEQGROUP_SIZE,
            parse_seq_group,
        )?;
        let attachments = parse_array(
            &data,
            hdr.attachmentindex,
            hdr.numattachments,
            "numattachments",
            ATTACHMENT_SIZE,
            parse_attachment,
        )?;
        let body_parts = parse_array(
            &data,
            hdr.bodypartindex,
            hdr.numbodyparts,
            "numbodyparts",
            BODY_PART_SIZE,
            parse_body_part,
        )?;
        let textures = parse_array(
            &data,
            hdr.textureindex,
            hdr.numtextures,
            "numtextures",
            TEXTURE_SIZE,
            parse_texture,
        )?;
        let file_name = if file_name.is_empty() {
            hdr.name.clone()
        } else {
            file_name
        };
        Ok(StudioModel {
            hdr,
            data,
            file_name,
            bones,
            bone_controllers,
            hitboxes,
            seqs,
            seq_groups,
            attachments,
            body_parts,
            textures,
            seq_group_cache: vec![None; MAXSTUDIOGROUPS],
        })
    }

    /// Переразбор извлечённых таблиц из текущего `data` (после BE-swap),
    /// кэш seqgroup'ов и file_name сохраняются.
    pub fn refresh_extracted(&mut self) -> Result<(), StudioError> {
        let fresh = StudioModel::parse_with_name(
            std::mem::take(&mut self.data),
            std::mem::take(&mut self.file_name),
        )?;
        self.hdr = fresh.hdr;
        self.data = fresh.data;
        self.file_name = fresh.file_name;
        self.bones = fresh.bones;
        self.bone_controllers = fresh.bone_controllers;
        self.hitboxes = fresh.hitboxes;
        self.seqs = fresh.seqs;
        self.seq_groups = fresh.seq_groups;
        self.attachments = fresh.attachments;
        self.body_parts = fresh.body_parts;
        self.textures = fresh.textures;
        Ok(())
    }

    pub fn bone(&self, i: usize) -> Option<&Bone> {
        self.bones.get(i)
    }

    pub fn seq(&self, i: usize) -> Option<&SeqDesc> {
        self.seqs.get(i)
    }

    /// Подмодели идут подряд сразу после массива bodypart'ов
    /// (&pbodypart[numbodyparts] в Mod_StudioComputeBounds), всего
    /// bodyCount = сумма nummodels по всем bodypart'ам.
    pub fn sub_models(&self) -> Result<Vec<SubModel>, StudioError> {
        let mut body_count: i32 = 0;
        for bp in &self.body_parts {
            body_count += bp.nummodels;
        }
        let n = checked_count("nummodels", body_count)?;
        let base = elem_offset(self.hdr.bodypartindex, 0, BODY_PART_SIZE)?
            + self.body_parts.len() * BODY_PART_SIZE;
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            out.push(parse_sub_model(&self.data, base + i * SUBMODEL_SIZE)?);
        }
        Ok(out)
    }

    /// Подмодели по modelindex конкретного bodypart'а (путь BE-0151/BE-скипа).
    pub fn sub_models_of(&self, bodypart: usize) -> Result<Vec<SubModel>, StudioError> {
        let bp = self
            .body_parts
            .get(bodypart)
            .ok_or(StudioError::IndexOutOfRange {
                index: bodypart as i32,
                count: self.body_parts.len() as i32,
            })?;
        let n = checked_count("nummodels", bp.nummodels)?;
        let base = elem_offset(bp.modelindex, 0, SUBMODEL_SIZE)?;
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            out.push(parse_sub_model(&self.data, base + i * SUBMODEL_SIZE)?);
        }
        Ok(out)
    }

    pub fn pivots_of(&self, seq: usize) -> Result<Vec<Pivot>, StudioError> {
        let s = self.seq(seq).ok_or(StudioError::IndexOutOfRange {
            index: seq as i32,
            count: self.seqs.len() as i32,
        })?;
        let n = checked_count("numpivots", s.numpivots)?;
        let base = elem_offset(s.pivotindex, 0, PIVOT_SIZE)?;
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            out.push(parse_pivot(&self.data, base + i * PIVOT_SIZE)?);
        }
        Ok(out)
    }

    /// Mod_StudioGetAnim: возвращает (группа, смещение anim-таблицы).
    /// Группа None — анимации в главном буфере модели; Some(g) — в
    /// загруженном seqgroup-буфере cache[g] (загрузка через `source`
    /// один раз, как paSequences в оригинале).
    pub fn anim_location(
        &mut self,
        seq_idx: usize,
        source: &dyn ByteSource,
    ) -> Result<(Option<usize>, usize), StudioError> {
        let pseqdesc = self
            .seqs
            .get(seq_idx)
            .cloned()
            .ok_or(StudioError::IndexOutOfRange {
                index: seq_idx as i32,
                count: self.seqs.len() as i32,
            })?;
        let animindex = usize::try_from(pseqdesc.animindex).map_err(|_| {
            StudioError::IndexOutOfRange {
                index: pseqdesc.animindex,
                count: 0,
            }
        })?;
        if pseqdesc.seqgroup == 0 {
            return Ok((None, animindex));
        }
        let g = usize::try_from(pseqdesc.seqgroup).map_err(|_| {
            StudioError::IndexOutOfRange {
                index: pseqdesc.seqgroup,
                count: MAXSTUDIOGROUPS as i32,
            }
        })?;
        if g >= MAXSTUDIOGROUPS {
            return Err(StudioError::IndexOutOfRange {
                index: pseqdesc.seqgroup,
                count: MAXSTUDIOGROUPS as i32,
            });
        }
        if self.seq_group_cache[g].is_none() {
            let path = seqgroup_file_path(&self.file_name, pseqdesc.seqgroup);
            let buf = source.load_file(&path)?;
            if buf.is_empty() {
                return Err(StudioError::LoadFailed(path));
            }
            let ident = read_u32_le(&buf, 0)?;
            if ident != IDSEQGRPHEADER {
                return Err(StudioError::BadSeqGroupIdent(ident));
            }
            self.seq_group_cache[g] = Some(buf);
        }
        Ok((Some(g), animindex))
    }

    /// BE-swap модели (Mod_StudioBigEndian с model != NULL): сначала
    /// загружает и свапает anim-таблицы внешних seqgroup'ов, затем
    /// главный буфер, затем переразбирает таблицы.
    pub fn big_endian(&mut self, source: Option<&dyn ByteSource>) -> Result<(), StudioError> {
        if self.hdr.ident as u32 != IDSTUDIOHEADER {
            return Ok(());
        }
        let seqs_snapshot = self.seqs.clone();
        let numbones = self.hdr.numbones;
        for (idx, sq) in seqs_snapshot.iter().enumerate() {
            if sq.seqgroup == 0 {
                continue;
            }
            let Some(src) = source else { continue };
            let (group, base) = self.anim_location(idx, src)?;
            if let Some(g) = group {
                let total = numbones * sq.numblends;
                if let Some(buf) = self.seq_group_cache[g].as_mut() {
                    // Временный забор: swap_anim_table работает с &mut [u8] буфера.
                    let mut tmp = std::mem::take(buf);
                    let r = swap_anim_table(&mut tmp, base, total, sq.numframes);
                    *buf = tmp;
                    r?;
                }
            }
        }
        studio_big_endian_bytes(&mut self.data)?;
        self.refresh_extracted()
    }
}

/// FS_FileBase (filesystem.c): basename без пути и расширения.
pub fn fs_file_base(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    if len == 0 {
        return String::new();
    }
    let mut end = len - 1;
    while end > 0 && chars[end] != '.' && chars[end] != '/' && chars[end] != '\\' {
        end -= 1;
    }
    if chars[end] != '.' {
        end = len - 1;
    } else {
        end = end.saturating_sub(1);
    }
    let mut start = len - 1;
    while start > 0 && chars[start] != '/' && chars[start] != '\\' {
        start -= 1;
    }
    // C: start<0 или нет разделителя -> 0, иначе start+1.
    let start = if chars[start] == '/' || chars[start] == '\\' {
        start + 1
    } else {
        0
    };
    if end < start {
        return String::new();
    }
    chars[start..=end].iter().collect()
}

/// FS_ExtractFilePath (filesystem.c): путь без финального компонента
/// и без завершающего разделителя; пустая строка для файла без пути.
pub fn fs_extract_file_path(path: &str) -> String {
    let chars: Vec<char> = path.chars().collect();
    if chars.is_empty() {
        return String::new();
    }
    let mut src = chars.len() - 1;
    while src > 0 && chars[src - 1] != '\\' && chars[src - 1] != '/' {
        src -= 1;
    }
    if src != 0 {
        chars[..src - 1].iter().collect()
    } else {
        String::new()
    }
}

/// "%s/%s%i%i.mdl" из Mod_StudioGetAnim (modelpath может быть пуст —
/// ведущий '/' в C сохраняется как есть).
pub fn seqgroup_file_path(model_name: &str, seqgroup: i32) -> String {
    format!(
        "{}/{}{}{}.mdl",
        fs_extract_file_path(model_name),
        fs_file_base(model_name),
        seqgroup / 10,
        seqgroup % 10
    )
}

// ---------------------------------------------------------------------------
// Вспомогательная математика (mathlib.c / matrixlib.c, dedup-копии)
// ---------------------------------------------------------------------------

pub fn bound(low: f32, num: f32, high: f32) -> f32 {
    // boundmin(boundmax(num, high), low)
    let x = if num < high { num } else { high };
    if x >= low {
        x
    } else {
        low
    }
}

pub fn bound_i(low: i32, num: i32, high: i32) -> i32 {
    let x = if num < high { num } else { high };
    if x >= low {
        x
    } else {
        low
    }
}

pub fn vector_compare(a: Vec3, b: Vec3) -> bool {
    a[0] == b[0] && a[1] == b[1] && a[2] == b[2]
}

pub fn dot_product_fabs(a: Vec3, b: Vec3) -> f32 {
    (a[0] * b[0]).abs() + (a[1] * b[1]).abs() + (a[2] * b[2]).abs()
}

/// AngleQuaternion (mathlib.c): углы уже в радианах, SinCos — обычный sin/cos.
pub fn angle_quaternion(angles: Vec3) -> Vec4 {
    let angle = angles[2] * 0.5;
    let (sy, cy) = angle.sin_cos();
    let angle = angles[1] * 0.5;
    let (sp, cp) = angle.sin_cos();
    let angle = angles[0] * 0.5;
    let (sr, cr) = angle.sin_cos();
    [
        sr * cp * cy - cr * sp * sy,
        cr * sp * cy + sr * cp * sy,
        cr * cp * sy - sr * sp * cy,
        cr * cp * cy + sr * sp * sy,
    ]
}

/// QuaternionSlerp (mathlib.c), включая ветку else с циклом i<3.
pub fn quaternion_slerp(p_in: Vec4, q_in: Vec4, t: f32) -> Vec4 {
    let mut p = p_in;
    let mut q = q_in;
    let mut a = 0.0f32;
    let mut b = 0.0f32;
    for i in 0..4 {
        a += (p[i] - q[i]) * (p[i] - q[i]);
        b += (p[i] + q[i]) * (p[i] + q[i]);
    }
    if a > b {
        for v in q.iter_mut() {
            *v = -*v;
        }
    }
    let cosom = p[0] * q[0] + p[1] * q[1] + p[2] * q[2] + p[3] * q[3];
    let mut qt = [0.0f32; 4];
    if (1.0f32 + cosom) > 0.000001f32 {
        let (sclp, sclq) = if (1.0f32 - cosom) > 0.000001f32 {
            let omega = cosom.acos();
            let sinom = omega.sin();
            (
                ((1.0f32 - t) * omega).sin() / sinom,
                (t * omega).sin() / sinom,
            )
        } else {
            (1.0f32 - t, t)
        };
        for i in 0..4 {
            qt[i] = sclp * p[i] + sclq * q[i];
        }
    } else {
        qt[0] = -q[1];
        qt[1] = q[0];
        qt[2] = -q[3];
        qt[3] = q[2];
        let sclp = ((1.0f32 - t) * (0.5f32 * std::f32::consts::PI)).sin();
        let sclq = (t * (0.5f32 * std::f32::consts::PI)).sin();
        for i in 0..3 {
            qt[i] = sclp * p[i] + sclq * qt[i];
        }
        let _ = &mut p;
    }
    qt
}

/// VectorAngles (mathlib.c).
pub fn vector_angles(forward: Vec3) -> Vec3 {
    let (pitch, yaw) = if forward[1] == 0.0 && forward[0] == 0.0 {
        let pitch = if forward[2] > 0.0 { 90.0 } else { 270.0 };
        (pitch, 0.0f32)
    } else {
        let mut yaw = (forward[1].atan2(forward[0]) * 180.0 / std::f32::consts::PI);
        if yaw < 0.0 {
            yaw += 360.0;
        }
        let tmp = (forward[0] * forward[0] + forward[1] * forward[1]).sqrt();
        let mut pitch = (forward[2].atan2(tmp) * 180.0 / std::f32::consts::PI);
        if pitch < 0.0 {
            pitch += 360.0;
        }
        (pitch, yaw)
    };
    [pitch, yaw, 0.0]
}

/// VectorNormalizeFast (mathlib.c): rsqrt через 1/sqrt.
pub fn vector_normalize_fast(v: &mut Vec3) {
    let ilength = 1.0f32 / (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    v[0] *= ilength;
    v[1] *= ilength;
    v[2] *= ilength;
}

pub fn matrix3x4_vector_transform(m: &Matrix3x4, v: Vec3) -> Vec3 {
    [
        v[0] * m[0][0] + v[1] * m[0][1] + v[2] * m[0][2] + m[0][3],
        v[0] * m[1][0] + v[1] * m[1][1] + v[2] * m[1][2] + m[1][3],
        v[0] * m[2][0] + v[1] * m[2][1] + v[2] * m[2][2] + m[2][3],
    ]
}

pub fn matrix3x4_origin(m: &Matrix3x4) -> Vec3 {
    [m[0][3], m[1][3], m[2][3]]
}

pub fn matrix3x4_concat(in1: &Matrix3x4, in2: &Matrix3x4) -> Matrix3x4 {
    let mut out = [[0.0f32; 4]; 3];
    for r in 0..3 {
        out[r][0] = in1[r][0] * in2[0][0] + in1[r][1] * in2[1][0] + in1[r][2] * in2[2][0];
        out[r][1] = in1[r][0] * in2[0][1] + in1[r][1] * in2[1][1] + in1[r][2] * in2[2][1];
        out[r][2] = in1[r][0] * in2[0][2] + in1[r][1] * in2[1][2] + in1[r][2] * in2[2][2];
        out[r][3] = in1[r][0] * in2[0][3] + in1[r][1] * in2[1][3] + in1[r][2] * in2[2][3] + in1[r][3];
    }
    out
}

pub fn matrix3x4_from_origin_quat(q: Vec4, origin: Vec3) -> Matrix3x4 {
    let mut out = [[0.0f32; 4]; 3];
    out[0][0] = 1.0 - 2.0 * q[1] * q[1] - 2.0 * q[2] * q[2];
    out[1][0] = 2.0 * q[0] * q[1] + 2.0 * q[3] * q[2];
    out[2][0] = 2.0 * q[0] * q[2] - 2.0 * q[3] * q[1];
    out[0][1] = 2.0 * q[0] * q[1] - 2.0 * q[3] * q[2];
    out[1][1] = 1.0 - 2.0 * q[0] * q[0] - 2.0 * q[2] * q[2];
    out[2][1] = 2.0 * q[1] * q[2] + 2.0 * q[3] * q[0];
    out[0][2] = 2.0 * q[0] * q[2] + 2.0 * q[3] * q[1];
    out[1][2] = 2.0 * q[1] * q[2] - 2.0 * q[3] * q[0];
    out[2][2] = 1.0 - 2.0 * q[0] * q[0] - 2.0 * q[1] * q[1];
    out[0][3] = origin[0];
    out[1][3] = origin[1];
    out[2][3] = origin[2];
    out
}

/// Matrix3x4_CreateFromEntity (matrixlib.c) со всеми fast-path ветками.
pub fn matrix3x4_create_from_entity(angles: Vec3, origin: Vec3, scale: f32) -> Matrix3x4 {
    const M_PI2: f32 = std::f32::consts::TAU;
    let mut out = [[0.0f32; 4]; 3];
    if angles[ROLL] != 0.0 {
        let (sy, cy) = (angles[YAW] * (M_PI2 / 360.0)).sin_cos();
        let (sp, cp) = (angles[PITCH] * (M_PI2 / 360.0)).sin_cos();
        let (sr, cr) = (angles[ROLL] * (M_PI2 / 360.0)).sin_cos();
        out[0][0] = (cp * cy) * scale;
        out[0][1] = (sr * sp * cy + cr * -sy) * scale;
        out[0][2] = (cr * sp * cy + -sr * -sy) * scale;
        out[0][3] = origin[0];
        out[1][0] = (cp * sy) * scale;
        out[1][1] = (sr * sp * sy + cr * cy) * scale;
        out[1][2] = (cr * sp * sy + -sr * cy) * scale;
        out[1][3] = origin[1];
        out[2][0] = (-sp) * scale;
        out[2][1] = (sr * cp) * scale;
        out[2][2] = (cr * cp) * scale;
        out[2][3] = origin[2];
    } else if angles[PITCH] != 0.0 {
        let (sy, cy) = (angles[YAW] * (M_PI2 / 360.0)).sin_cos();
        let (sp, cp) = (angles[PITCH] * (M_PI2 / 360.0)).sin_cos();
        out[0][0] = (cp * cy) * scale;
        out[0][1] = (-sy) * scale;
        out[0][2] = (sp * cy) * scale;
        out[0][3] = origin[0];
        out[1][0] = (cp * sy) * scale;
        out[1][1] = cy * scale;
        out[1][2] = (sp * sy) * scale;
        out[1][3] = origin[1];
        out[2][0] = (-sp) * scale;
        out[2][1] = 0.0;
        out[2][2] = cp * scale;
        out[2][3] = origin[2];
    } else if angles[YAW] != 0.0 {
        let (sy, cy) = (angles[YAW] * (M_PI2 / 360.0)).sin_cos();
        out[0][0] = cy * scale;
        out[0][1] = (-sy) * scale;
        out[0][2] = 0.0;
        out[0][3] = origin[0];
        out[1][0] = sy * scale;
        out[1][1] = cy * scale;
        out[1][2] = 0.0;
        out[1][3] = origin[1];
        out[2][0] = 0.0;
        out[2][1] = 0.0;
        out[2][2] = scale;
        out[2][3] = origin[2];
    } else {
        out[0][0] = scale;
        out[0][3] = origin[0];
        out[1][1] = scale;
        out[1][3] = origin[1];
        out[2][2] = scale;
        out[2][3] = origin[2];
    }
    out
}

// ---------------------------------------------------------------------------
// Анимации: поиск спанов mstudioanimvalue_t (общий алгоритм оригинала)
// ---------------------------------------------------------------------------

/// (valid,total) записи mstudioanimvalue_t по байтовому смещению.
fn anim_num(buf: &[u8], pos: usize) -> Result<(i32, i32), StudioError> {
    let b = slice_at(buf, pos, 2)?;
    Ok((b[0] as i32, b[1] as i32))
}

fn anim_value(buf: &[u8], pos: usize) -> Result<i16, StudioError> {
    read_i16_le(buf, pos)
}

/// Тот же span-поиск, что в CalcBonePosition/CalcBoneQuaterion и BE-свапе:
/// возвращает (позиция элемента-указателя, k внутри спана).
fn anim_seek(buf: &[u8], start: usize, frame: i32) -> Result<(usize, i32), StudioError> {
    let mut pos = start;
    let mut k = frame;
    let (valid, total) = anim_num(buf, pos)?;
    if total < valid {
        k = 0;
    }
    loop {
        let (valid, total) = anim_num(buf, pos)?;
        if total > k {
            break;
        }
        k -= total;
        pos += (valid + 1) as usize * 2;
        let (valid2, total2) = anim_num(buf, pos)?;
        if total2 < valid2 {
            k = 0;
        }
    }
    Ok((pos, k))
}

// ---------------------------------------------------------------------------
// Чистая логика костей (Mod_StudioCalcBoneAdj/Quaterion/Position/Rotations,
// Mod_StudioEstimateFrame, Mod_StudioSlerpBones)
// ---------------------------------------------------------------------------

/// Mod_StudioCalcBoneAdj. `value` в C не сбрасывается между j (сохраняется
/// от предыдущего контроллера при i>MAXSTUDIOCONTROLLERS) — повторено.
pub fn studio_calc_bone_adj(
    adj: &mut [f32; MAXSTUDIOCONTROLLERS],
    controllers: &[BoneController],
    pcontroller: &[u8],
) {
    let mut value = 0.0f32;
    for (j, bc) in controllers.iter().enumerate() {
        let i = bc.index;
        if i == STUDIO_MOUTH {
            continue;
        }
        if i <= MAXSTUDIOCONTROLLERS as i32 {
            // C читает pcontroller[i] при i<=8 (в ent 4 байта — UB при i>3);
            // здесь безопасный get с дефолтом 0.
            let c = if i >= 0 {
                pcontroller.get(i as usize).copied().unwrap_or(0) as f32
            } else {
                0.0
            };
            if bc.type_ & STUDIO_RLOOP != 0 {
                value = c * (360.0f32 / 256.0f32) + bc.start;
            } else {
                value = c / 255.0f32;
                value = bound(0.0, value, 1.0);
                value = (1.0 - value) * bc.start + value * bc.end;
            }
        }
        if j >= MAXSTUDIOCONTROLLERS {
            break; // C: adj[j] вне adj[MAXSTUDIOCONTROLLERS] — защита от OOB
        }
        match bc.type_ & STUDIO_TYPES {
            STUDIO_XR | STUDIO_YR | STUDIO_ZR => {
                adj[j] = value * (std::f32::consts::PI / 180.0);
            }
            STUDIO_X | STUDIO_Y | STUDIO_Z => {
                adj[j] = value;
            }
            _ => {}
        }
    }
}

/// Mod_StudioCalcBoneQuaterion. `panim_base` — начало mstudioanim_t этой кости.
pub fn studio_calc_bone_quaternion(
    frame: i32,
    s: f32,
    pbone: &Bone,
    panim: &[u8],
    panim_base: usize,
    adj: &[f32; MAXSTUDIOCONTROLLERS],
) -> Result<Vec4, StudioError> {
    let offsets = parse_anim_offsets(panim, panim_base)?;
    let mut angle1 = [0.0f32; 3];
    let mut angle2 = [0.0f32; 3];
    for j in 0..3 {
        if offsets[j + 3] == 0 {
            angle1[j] = pbone.value[j + 3];
            angle2[j] = pbone.value[j + 3];
        } else {
            let start = panim_base + offsets[j + 3] as usize;
            let (pos, k) = anim_seek(panim, start, frame)?;
            let (valid, total) = anim_num(panim, pos)?;
            let val = |idx: i32| -> Result<f32, StudioError> {
                Ok(anim_value(panim, pos + idx as usize * 2)? as f32)
            };
            if valid > k {
                angle1[j] = val(k + 1)?;
                if valid > k + 1 {
                    angle2[j] = val(k + 2)?;
                } else if total > k + 1 {
                    angle2[j] = angle1[j];
                } else {
                    angle2[j] = val(valid + 2)?;
                }
            } else {
                angle1[j] = val(valid)?;
                if total > k + 1 {
                    angle2[j] = angle1[j];
                } else {
                    angle2[j] = val(valid + 2)?;
                }
            }
            angle1[j] = pbone.value[j + 3] + angle1[j] * pbone.scale[j + 3];
            angle2[j] = pbone.value[j + 3] + angle2[j] * pbone.scale[j + 3];
        }
        if pbone.bonecontroller[j + 3] != -1 {
            let ci = pbone.bonecontroller[j + 3];
            if ci >= 0 && (ci as usize) < MAXSTUDIOCONTROLLERS {
                angle1[j] += adj[ci as usize];
                angle2[j] += adj[ci as usize];
            }
        }
    }
    if !vector_compare(angle1, angle2) {
        let q1 = angle_quaternion(angle1);
        let q2 = angle_quaternion(angle2);
        Ok(quaternion_slerp(q1, q2, s))
    } else {
        Ok(angle_quaternion(angle1))
    }
}

/// Mod_StudioCalcBonePosition (`adj=None` == NULL в C).
pub fn studio_calc_bone_position(
    frame: i32,
    s: f32,
    pbone: &Bone,
    panim: &[u8],
    panim_base: usize,
    adj: Option<&[f32; MAXSTUDIOCONTROLLERS]>,
) -> Result<Vec3, StudioError> {
    let offsets = parse_anim_offsets(panim, panim_base)?;
    let mut pos = [0.0f32; 3];
    for j in 0..3 {
        pos[j] = pbone.value[j];
        if offsets[j] != 0 {
            let start = panim_base + offsets[j] as usize;
            let (vpos, k) = anim_seek(panim, start, frame)?;
            let (valid, total) = anim_num(panim, vpos)?;
            let val = |idx: i32| -> Result<f32, StudioError> {
                Ok(anim_value(panim, vpos + idx as usize * 2)? as f32)
            };
            if valid > k {
                if valid > k + 1 {
                    pos[j] += (val(k + 1)? * (1.0 - s) + s * val(k + 2)?) * pbone.scale[j];
                } else {
                    pos[j] += val(k + 1)? * pbone.scale[j];
                }
            } else if total <= k + 1 {
                pos[j] += (val(valid)? * (1.0 - s) + s * val(valid + 2)?) * pbone.scale[j];
            } else {
                pos[j] += val(valid)? * pbone.scale[j];
            }
        }
        if pbone.bonecontroller[j] != -1 {
            if let Some(adj) = adj {
                let ci = pbone.bonecontroller[j];
                if ci >= 0 && (ci as usize) < MAXSTUDIOCONTROLLERS {
                    pos[j] += adj[ci as usize];
                }
            }
        }
    }
    Ok(pos)
}

/// Mod_StudioCalcRotations: `panim` — начало anim-таблицы бленда,
/// кость i берётся по panim_base + i*ANIM_SIZE.
#[allow(clippy::too_many_arguments)]
pub fn studio_calc_rotations(
    boneused: &[usize],
    pcontroller: &[u8],
    pos: &mut [Vec3],
    q: &mut [Vec4],
    pseqdesc: &SeqDesc,
    bones: &[Bone],
    controllers: &[BoneController],
    panim: &[u8],
    panim_base: usize,
    f_in: f32,
) -> Result<(), StudioError> {
    let mut adj = [0.0f32; MAXSTUDIOCONTROLLERS];
    let mut f = f_in;
    if f > (pseqdesc.numframes - 1) as f32 {
        f = 0.0;
    } else if f < -0.01 {
        f = -0.01;
    }
    let frame = f as i32;
    let s = f - frame as f32;
    studio_calc_bone_adj(&mut adj, controllers, pcontroller);
    for &i in boneused.iter().rev() {
        let pbone = bones.get(i).ok_or(StudioError::IndexOutOfRange {
            index: i as i32,
            count: bones.len() as i32,
        })?;
        let base = panim_base + i * ANIM_SIZE;
        let quat = studio_calc_bone_quaternion(frame, s, pbone, panim, base, &adj)?;
        let position = studio_calc_bone_position(frame, s, pbone, panim, base, Some(&adj))?;
        if i < q.len() {
            q[i] = quat;
        }
        if i < pos.len() {
            pos[i] = position;
        }
    }
    let mb = pseqdesc.motionbone;
    if mb >= 0 && (mb as usize) < pos.len() {
        let mb = mb as usize;
        if pseqdesc.motiontype & STUDIO_X != 0 {
            pos[mb][0] = 0.0;
        }
        if pseqdesc.motiontype & STUDIO_Y != 0 {
            pos[mb][1] = 0.0;
        }
        if pseqdesc.motiontype & STUDIO_Z != 0 {
            pos[mb][2] = 0.0;
        }
    }
    Ok(())
}

/// Mod_StudioEstimateFrame (double-арифметика оригинала сохранена).
pub fn studio_estimate_frame(frame: f32, pseqdesc: &SeqDesc) -> f32 {
    let mut f: f64 = if pseqdesc.numframes <= 1 {
        0.0
    } else {
        (frame as f64 * (pseqdesc.numframes - 1) as f64) / 256.0
    };
    if pseqdesc.flags & STUDIO_LOOPING != 0 {
        if pseqdesc.numframes > 1 {
            let nf = (pseqdesc.numframes - 1) as f64;
            f -= (f / nf) as i32 as f64 * nf;
        }
        if f < 0.0 {
            f += (pseqdesc.numframes - 1) as f64;
        }
    } else {
        if f >= pseqdesc.numframes as f64 - 1.001 {
            f = pseqdesc.numframes as f64 - 1.001;
        }
        if f < 0.0 {
            f = 0.0;
        }
    }
    f as f32
}

/// Mod_StudioSlerpBones.
pub fn studio_slerp_bones(
    q1: &mut [Vec4],
    pos1: &mut [Vec3],
    q2: &[Vec4],
    pos2: &[Vec3],
    s_in: f32,
    numbones: usize,
) {
    let s = bound(0.0, s_in, 1.0);
    let s1 = 1.0 - s;
    let n = numbones.min(q1.len()).min(q2.len()).min(pos1.len()).min(pos2.len());
    for i in 0..n {
        q1[i] = quaternion_slerp(q1[i], q2[i], s);
        pos1[i][0] = pos1[i][0] * s1 + pos2[i][0] * s;
        pos1[i][1] = pos1[i][1] * s1 + pos2[i][1] * s;
        pos1[i][2] = pos1[i][2] * s1 + pos2[i][2] * s;
    }
}

// ---------------------------------------------------------------------------
// Кэш студийных расчётов + hull'ы (глобалы оригинала -> StudioContext)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StudioCacheEntry {
    pub frame: f32,
    pub sequence: i32,
    pub angles: Vec3,
    pub origin: Vec3,
    pub size: Vec3,
    pub controler: [u8; 4],
    pub blending: [u8; 2],
    pub model: ModelId,
    pub current_hull: u32,
    pub current_plane: u32,
    pub numhitboxes: u32,
}

/// dedup: все статики mod_studio.c одним объектом состояния.
pub struct StudioContext {
    pub initialized: bool,
    pub clipnodes: [ClipNode; 6],
    pub planes: Vec<Plane>,          // studio_planes[768]
    pub hulls: Vec<Hull>,            // studio_hull[MAXSTUDIOBONES]
    pub hull_hitgroup: Vec<u32>,     // studio_hull_hitgroup[]
    pub bones: Vec<Matrix3x4>,       // studio_bones[]
    pub transform: Matrix3x4,        // studio_transform
    pub cache: [StudioCacheEntry; STUDIO_CACHESIZE],
    pub cache_hull: Vec<Hull>,
    pub cache_planes: Vec<Plane>,
    pub cache_hull_hitgroup: Vec<u32>,
    pub cache_current: i32,
    pub cache_current_hull: i32,
    pub cache_current_plane: i32,
}

impl Default for StudioContext {
    fn default() -> Self {
        StudioContext {
            initialized: false,
            clipnodes: [ClipNode::default(); 6],
            planes: vec![Plane::default(); 768],
            hulls: vec![Hull::default(); MAXSTUDIOBONES],
            hull_hitgroup: vec![0; MAXSTUDIOBONES],
            bones: vec![MATRIX3X4_IDENTITY; MAXSTUDIOBONES],
            transform: MATRIX3X4_IDENTITY,
            cache: [StudioCacheEntry::default(); STUDIO_CACHESIZE],
            cache_hull: vec![Hull::default(); MAXSTUDIOBONES],
            cache_planes: vec![Plane::default(); 768],
            cache_hull_hitgroup: vec![0; MAXSTUDIOBONES],
            cache_current: 0,
            cache_current_hull: 0,
            cache_current_plane: 0,
        }
    }
}

impl StudioContext {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mod_InitStudioHull.
    pub fn init_studio_hull(&mut self) {
        if self.hulls[0].plane_offset != usize::MAX {
            return; // already initialized
        }
        for i in 0..6 {
            self.clipnodes[i].planenum = i as i32;
            let side = i & 1;
            self.clipnodes[i].children[side] = CONTENTS_EMPTY;
            self.clipnodes[i].children[side ^ 1] = if i != 5 {
                (i + 1) as i32
            } else {
                CONTENTS_SOLID
            };
        }
        for i in 0..MAXSTUDIOBONES {
            self.hulls[i].clipnode_offset = 0;
            self.hulls[i].plane_offset = i * 6;
            self.hulls[i].firstclipnode = 0;
            self.hulls[i].lastclipnode = 5;
        }
        self.initialized = true;
    }

    /// Mod_ClearStudioCache.
    pub fn clear_studio_cache(&mut self) {
        self.cache = [StudioCacheEntry::default(); STUDIO_CACHESIZE];
        self.cache_current_hull = 0;
        self.cache_current_plane = 0;
        self.cache_current = 0;
    }

    /// Mod_AddToStudioCache (numhitboxes — уже со скип-шield поправкой C).
    #[allow(clippy::too_many_arguments)]
    pub fn add_to_studio_cache(
        &mut self,
        frame: f32,
        sequence: i32,
        angles: Vec3,
        origin: Vec3,
        size: Vec3,
        pcontroller: &[u8],
        pblending: &[u8],
        model: ModelId,
        numhitboxes: u32,
    ) {
        if numhitboxes as i32 + self.cache_current_hull >= MAXSTUDIOBONES_I32 {
            self.clear_studio_cache();
        }
        self.cache_current += 1;
        let slot = (self.cache_current as usize) & STUDIO_CACHEMASK;
        let mut ctrl = [0u8; 4];
        let mut blend = [0u8; 2];
        for i in 0..4 {
            ctrl[i] = pcontroller.get(i).copied().unwrap_or(0);
        }
        for i in 0..2 {
            blend[i] = pblending.get(i).copied().unwrap_or(0);
        }
        self.cache[slot] = StudioCacheEntry {
            frame,
            sequence,
            angles,
            origin,
            size,
            controler: ctrl,
            blending: blend,
            model,
            current_hull: self.cache_current_hull as u32,
            current_plane: self.cache_current_plane as u32,
            numhitboxes,
        };
        let n = numhitboxes as usize;
        let ch = self.cache_current_hull as usize;
        let cp = self.cache_current_plane as usize;
        let copy_n = n.min(MAXSTUDIOBONES - ch.min(MAXSTUDIOBONES));
        for i in 0..copy_n {
            self.cache_hull[ch + i] = self.hulls[i];
            self.cache_hull_hitgroup[ch + i] = self.hull_hitgroup[i];
        }
        let copy_p = (n * 6).min(768usize.saturating_sub(cp.min(768)));
        for i in 0..copy_p {
            self.cache_planes[cp + i] = self.planes[i];
        }
        self.cache_current_hull += numhitboxes as i32;
        self.cache_current_plane += (numhitboxes * 6) as i32;
    }

    /// Mod_CheckStudioCache: возвращает индекс слота или None.
    pub fn check_studio_cache(
        &self,
        model: ModelId,
        frame: f32,
        sequence: i32,
        angles: Vec3,
        origin: Vec3,
        size: Vec3,
        pcontroller: &[u8],
        pblending: &[u8],
    ) -> Option<usize> {
        for i in 0..STUDIO_CACHESIZE {
            let idx = ((self.cache_current - i as i32) as usize) & STUDIO_CACHEMASK;
            let c = &self.cache[idx];
            let mut ctrl_ok = true;
            let mut blend_ok = true;
            for k in 0..4 {
                if c.controler[k] != pcontroller.get(k).copied().unwrap_or(0) {
                    ctrl_ok = false;
                }
            }
            for k in 0..2 {
                if c.blending[k] != pblending.get(k).copied().unwrap_or(0) {
                    blend_ok = false;
                }
            }
            if c.model == model
                && c.frame == frame
                && c.sequence == sequence
                && vector_compare(angles, c.angles)
                && vector_compare(origin, c.origin)
                && vector_compare(size, c.size)
                && ctrl_ok
                && blend_ok
            {
                return Some(idx);
            }
        }
        None
    }

    /// Mod_SetStudioHullPlane (type=5 — PLANE_ANY в оригинале).
    pub fn set_studio_hull_plane(&self, bone: usize, axis: usize, offset: f32) -> Plane {
        let b = self.bones[bone];
        let normal = [b[0][axis], b[1][axis], b[2][axis]];
        let dist = normal[0] * b[0][3] + normal[1] * b[1][3] + normal[2] * b[2][3] + offset;
        Plane {
            type_: 5,
            dist,
            normal,
            signbits: 0,
        }
    }

    /// SV_StudioSetupBones (builtin gBlendAPI): заполняет self.transform/self.bones.
    #[allow(clippy::too_many_arguments)]
    pub fn setup_bones(
        &mut self,
        model: &mut StudioModel,
        source: &dyn ByteSource,
        frame: f32,
        sequence_in: i32,
        angles: Vec3,
        origin: Vec3,
        pcontroller: &[u8],
        pblending: &[u8],
        i_bone_in: i32,
    ) -> Result<(), StudioError> {
        let mut sequence = sequence_in;
        if sequence < 0 || sequence >= model.hdr.numseq {
            sequence = 0;
        }
        let seq_idx = sequence as usize;
        let pseqdesc = model.seqs.get(seq_idx).cloned().ok_or(
            StudioError::IndexOutOfRange {
                index: sequence,
                count: model.hdr.numseq,
            },
        )?;
        let numbones_hdr = model.hdr.numbones;
        let alloc = (numbones_hdr.max(0) as usize).max(model.bones.len()).max(1);
        let mut i_bone = i_bone_in;
        if i_bone < -1 || i_bone >= numbones_hdr {
            i_bone = 0;
        }
        // boneused: -1 -> все кости в обратном порядке; иначе цепочка родителей.
        let mut boneused: Vec<usize> = Vec::new();
        if i_bone == -1 {
            for i in 0..model.bones.len() {
                boneused.push(i);
            }
            boneused.reverse();
        } else {
            let mut cur = i_bone;
            let mut guard = 0usize;
            while cur != -1 && guard <= model.bones.len() {
                guard += 1;
                let Some(b) = model.bones.get(cur as usize) else { break };
                boneused.push(cur as usize);
                cur = b.parent;
            }
        }
        let (group, anim_base) = model.anim_location(seq_idx, source)?;
        let f = studio_estimate_frame(frame, &pseqdesc);

        let mut pos: Vec<Vec3> = vec![[0.0; 3]; alloc];
        let mut quat: Vec<Vec4> = vec![[0.0; 4]; alloc];
        {
            let anim_buf: &[u8] = match group {
                None => &model.data,
                Some(g) => match model.seq_group_cache.get(g).and_then(|o| o.as_ref()) {
                    Some(b) => b,
                    None => &model.data,
                },
            };
            studio_calc_rotations(
                &boneused,
                pcontroller,
                &mut pos,
                &mut quat,
                &pseqdesc,
                &model.bones,
                &model.bone_controllers,
                anim_buf,
                anim_base,
                f,
            )?;
            if pseqdesc.numblends > 1 {
                let mut pos2: Vec<Vec3> = vec![[0.0; 3]; alloc];
                let mut q2: Vec<Vec4> = vec![[0.0; 4]; alloc];
                let base2 = anim_base + model.bones.len() * ANIM_SIZE;
                studio_calc_rotations(
                    &boneused,
                    pcontroller,
                    &mut pos2,
                    &mut q2,
                    &pseqdesc,
                    &model.bones,
                    &model.bone_controllers,
                    anim_buf,
                    base2,
                    f,
                )?;
                let s = pblending.get(0).copied().unwrap_or(0) as f32 / 255.0;
                studio_slerp_bones(&mut quat, &mut pos, &q2, &pos2, s, alloc);
                if pseqdesc.numblends == 4 {
                    let mut pos3: Vec<Vec3> = vec![[0.0; 3]; alloc];
                    let mut q3: Vec<Vec4> = vec![[0.0; 4]; alloc];
                    let mut pos4: Vec<Vec3> = vec![[0.0; 3]; alloc];
                    let mut q4: Vec<Vec4> = vec![[0.0; 4]; alloc];
                    let base3 = base2 + model.bones.len() * ANIM_SIZE;
                    let base4 = base3 + model.bones.len() * ANIM_SIZE;
                    studio_calc_rotations(
                        &boneused,
                        pcontroller,
                        &mut pos3,
                        &mut q3,
                        &pseqdesc,
                        &model.bones,
                        &model.bone_controllers,
                        anim_buf,
                        base3,
                        f,
                    )?;
                    studio_calc_rotations(
                        &boneused,
                        pcontroller,
                        &mut pos4,
                        &mut q4,
                        &pseqdesc,
                        &model.bones,
                        &model.bone_controllers,
                        anim_buf,
                        base4,
                        f,
                    )?;
                    let s = pblending.get(0).copied().unwrap_or(0) as f32 / 255.0;
                    studio_slerp_bones(&mut q3, &mut pos3, &q4, &pos4, s, alloc);
                    let s = pblending.get(1).copied().unwrap_or(0) as f32 / 255.0;
                    studio_slerp_bones(&mut quat, &mut pos, &q3, &pos3, s, alloc);
                }
            }
        }

        self.transform = matrix3x4_create_from_entity(angles, origin, 1.0);
        for &i in boneused.iter().rev() {
            let Some(pb) = model.bones.get(i) else { continue };
            let parent = pb.parent;
            let bonematrix = matrix3x4_from_origin_quat(quat[i], pos[i]);
            self.bones[i] = if parent == -1 {
                let t = self.transform;
                matrix3x4_concat(&t, &bonematrix)
            } else {
                let p = self.bones[parent as usize];
                matrix3x4_concat(&p, &bonematrix)
            };
        }
        Ok(())
    }

    /// Mod_HullForStudio: возвращает numhitboxes; hull'ы лежат в self.hulls[0..n],
    /// плоскости — в self.planes (по 6 на хитбокс), hitgroup'ы — в hull_hitgroup.
    #[allow(clippy::too_many_arguments)]
    pub fn hull_for_studio(
        &mut self,
        model: &mut StudioModel,
        source: &dyn ByteSource,
        model_id: ModelId,
        frame: f32,
        sequence: i32,
        angles: Vec3,
        origin: Vec3,
        size: Vec3,
        pcontroller: &[u8],
        pblending: &[u8],
        opts: &HullOptions,
    ) -> Result<u32, StudioError> {
        let skip_shield = (opts.skip_shield_mode == 1 && opts.has_edict && opts.edict_gamestate == 1)
            || opts.skip_shield_mode == 2;
        if opts.use_cache {
            if let Some(idx) = self.check_studio_cache(
                model_id,
                frame,
                sequence,
                angles,
                origin,
                size,
                pcontroller,
                pblending,
            ) {
                let entry = self.cache[idx];
                let n = entry.numhitboxes as usize;
                let ch = entry.current_hull as usize;
                let cp = entry.current_plane as usize;
                for i in 0..n.min(MAXSTUDIOBONES) {
                    if ch + i < self.cache_hull.len() {
                        self.hulls[i] = self.cache_hull[ch + i];
                    }
                    if ch + i < self.cache_hull_hitgroup.len() {
                        self.hull_hitgroup[i] = self.cache_hull_hitgroup[ch + i];
                    }
                }
                for i in 0..(n * 6).min(768) {
                    if cp + i < self.cache_planes.len() {
                        self.planes[i] = self.cache_planes[cp + i];
                    }
                }
                return Ok(entry.numhitboxes);
            }
        }
        // hdr уже провалидирован parse'ом (Mod_Extradata == NULL -> NotAStudioModel).
        if model.hdr.ident as u32 != IDSTUDIOHEADER {
            return Err(StudioError::NotAStudioModel);
        }
        let mut angles2 = angles;
        if !opts.compensate_quake_bug {
            angles2[PITCH] = -angles2[PITCH];
        }
        self.setup_bones(
            model,
            source,
            frame,
            sequence,
            angles2,
            origin,
            pcontroller,
            pblending,
            -1,
        )?;
        self.init_studio_hull();
        let numhitboxes = model.hdr.numhitboxes.max(0) as usize;
        for i in 0..numhitboxes.min(model.hitboxes.len()).min(MAXSTUDIOBONES) {
            let hb = model.hitboxes[i].clone();
            self.hull_hitgroup[i] = hb.group as u32;
            let j = i * 6;
            let bone = hb.bone as usize;
            if bone >= MAXSTUDIOBONES {
                continue;
            }
            self.planes[j] = self.set_studio_hull_plane(bone, 0, hb.bbmax[0]);
            self.planes[j + 1] = self.set_studio_hull_plane(bone, 0, hb.bbmin[0]);
            self.planes[j + 2] = self.set_studio_hull_plane(bone, 1, hb.bbmax[1]);
            self.planes[j + 3] = self.set_studio_hull_plane(bone, 1, hb.bbmin[1]);
            self.planes[j + 4] = self.set_studio_hull_plane(bone, 2, hb.bbmax[2]);
            self.planes[j + 5] = self.set_studio_hull_plane(bone, 2, hb.bbmin[2]);
            self.planes[j].dist += dot_product_fabs(self.planes[j].normal, size);
            self.planes[j + 1].dist -= dot_product_fabs(self.planes[j + 1].normal, size);
            self.planes[j + 2].dist += dot_product_fabs(self.planes[j + 2].normal, size);
            self.planes[j + 3].dist -= dot_product_fabs(self.planes[j + 3].normal, size);
            self.planes[j + 4].dist += dot_product_fabs(self.planes[j + 4].normal, size);
            self.planes[j + 5].dist -= dot_product_fabs(self.planes[j + 5].normal, size);
        }
        let mut n = model.hdr.numhitboxes as u32;
        if skip_shield {
            n = n.saturating_sub(1);
        }
        if opts.use_cache {
            self.add_to_studio_cache(
                frame,
                sequence,
                angles,
                origin,
                size,
                pcontroller,
                pblending,
                model_id,
                n,
            );
        }
        Ok(n)
    }

    /// Mod_HitgroupForStudioHull.
    pub fn hitgroup_for_studio_hull(&self, index: usize) -> u32 {
        self.hull_hitgroup.get(index).copied().unwrap_or(0)
    }

    /// Mod_StudioGetAttachment. Возвращает (origin, angles): origin всегда
    /// при запросе, angles — Vec3::default, если не разрешены/не запрошены
    /// (в C out-параметры могут быть NULL — здесь запрос явный флагами).
    #[allow(clippy::too_many_arguments)]
    pub fn get_attachment(
        &mut self,
        model: &mut StudioModel,
        source: &dyn ByteSource,
        ent: &EntState,
        i_attachment_in: i32,
        want_origin: bool,
        want_angles: bool,
        allow_attachment_angles: bool,
        compensate_quake_bug: bool,
    ) -> Result<Option<(Option<Vec3>, Option<Vec3>)>, StudioError> {
        let mut num_att = model.hdr.numattachments;
        if num_att <= 0 {
            return Ok(None);
        }
        if num_att > MAXSTUDIOATTACHMENTS as i32 {
            num_att = MAXSTUDIOATTACHMENTS as i32; // reduce it (C мутирует hdr)
        }
        // C: bound(0, i, numattachments) — допускает i==num (OOB-чтение);
        // безопасный порт возвращает None при выходе за таблицу.
        let i_attachment = bound_i(0, i_attachment_in, num_att);
        let Some(att) = model.attachments.get(i_attachment as usize).cloned() else {
            return Ok(None);
        };
        let mut angles2 = ent.angles;
        if !compensate_quake_bug {
            angles2[PITCH] = -angles2[PITCH];
        }
        self.setup_bones(
            model,
            source,
            ent.frame,
            ent.sequence,
            angles2,
            ent.origin,
            &ent.controller,
            &ent.blending,
            att.bone,
        )?;
        let bone = att.bone as usize;
        if bone >= self.bones.len() {
            return Ok(None);
        }
        let origin = if want_origin {
            Some(matrix3x4_vector_transform(&self.bones[bone], att.org))
        } else {
            None
        };
        let angles = if allow_attachment_angles && want_origin && want_angles {
            if let Some(org) = origin {
                let bonepos = matrix3x4_origin(&self.bones[bone]);
                let mut forward = [
                    org[0] - bonepos[0],
                    org[1] - bonepos[1],
                    org[2] - bonepos[2],
                ];
                vector_normalize_fast(&mut forward);
                Some(vector_angles(forward))
            } else {
                None
            }
        } else {
            None
        };
        Ok(Some((origin, angles)))
    }

    /// Mod_GetBonePosition.
    pub fn get_bone_position(
        &mut self,
        model: &mut StudioModel,
        source: &dyn ByteSource,
        ent: &EntState,
        i_bone: i32,
        want_origin: bool,
        want_angles: bool,
    ) -> Result<Option<(Option<Vec3>, Option<Vec3>)>, StudioError> {
        self.setup_bones(
            model,
            source,
            ent.frame,
            ent.sequence,
            ent.angles,
            ent.origin,
            &ent.controller,
            &ent.blending,
            i_bone,
        )?;
        if i_bone < 0 || (i_bone as usize) >= self.bones.len() {
            // C читает studio_bones[iBone] без проверки (при -1 — OOB).
            return Ok(None);
        }
        let b = self.bones[i_bone as usize];
        let origin = if want_origin {
            Some(matrix3x4_origin(&b))
        } else {
            None
        };
        let angles = if want_angles {
            Some(vector_angles([b[0][0], b[0][1], b[0][2]]))
        } else {
            None
        };
        Ok(Some((origin, angles)))
    }
}

// ---------------------------------------------------------------------------
// Bounds (Mod_StudioBoundVertex / AccumulateBoneVerts / ComputeBounds /
// Mod_GetStudioBounds)
// ---------------------------------------------------------------------------

/// Mod_StudioBoundVertex.
pub fn studio_bound_vertex(mins: &mut Vec3, maxs: &mut Vec3, counter: &mut i32, vertex: Vec3) {
    if *counter == 0 {
        *mins = vertex;
        *maxs = vertex;
    } else {
        for i in 0..3 {
            if vertex[i] < mins[i] {
                mins[i] = vertex[i];
            }
            if vertex[i] > maxs[i] {
                maxs[i] = vertex[i];
            }
        }
    }
    *counter += 1;
}

/// Mod_StudioAccumulateBoneVerts.
pub fn studio_accumulate_bone_verts(
    mins1: &mut Vec3,
    maxs1: &mut Vec3,
    counter1: &mut i32,
    mins2: &mut Vec3,
    maxs2: &mut Vec3,
    counter2: &mut i32,
) {
    if *counter2 <= 0 {
        return;
    }
    let midpoint = [
        (maxs2[0] - mins2[0]) * 0.5,
        (maxs2[1] - mins2[1]) * 0.5,
        (maxs2[2] - mins2[2]) * 0.5,
    ];
    studio_bound_vertex(mins1, maxs1, counter1, midpoint);
    studio_bound_vertex(mins1, maxs1, counter1, [-midpoint[0], -midpoint[1], -midpoint[2]]);
    *mins2 = [0.0; 3];
    *maxs2 = [0.0; 3];
    *counter2 = 0;
}

/// Mod_StudioComputeBounds над сырым буфером. Внимание — сохранены quirks
/// оригинала: подмодели идут подряд после bodypart'ов, а panim для каждой
/// последовательности берётся из главного буфера (seqgroup игнорируется).
pub fn studio_compute_bounds(buffer: &mut [u8]) -> Result<(Vec3, Vec3), StudioError> {
    let hdr = parse_header(buffer)?;
    let mut vecmins1 = [0.0f32; 3];
    let mut vecmaxs1 = [0.0f32; 3];
    let mut vecmins2 = [0.0f32; 3];
    let mut vecmaxs2 = [0.0f32; 3];
    let mut counter1: i32 = 0;
    let mut counter2: i32 = 0;

    let numbodyparts = checked_count("numbodyparts", hdr.numbodyparts)?;
    let bp_base = elem_offset(hdr.bodypartindex, 0, BODY_PART_SIZE)?;
    let mut body_count: i32 = 0;
    let mut bodyparts: Vec<BodyPart> = Vec::with_capacity(numbodyparts);
    for i in 0..numbodyparts {
        let bp = parse_body_part(buffer, bp_base + i * BODY_PART_SIZE)?;
        body_count += bp.nummodels;
        bodyparts.push(bp);
    }
    let _ = &bodyparts;
    let sub_base = bp_base + numbodyparts * BODY_PART_SIZE;

    let nsub = checked_count("nummodels", body_count)?;
    for i in 0..nsub {
        let sm = parse_sub_model(buffer, sub_base + i * SUBMODEL_SIZE)?;
        let nv = checked_count("numverts", sm.numverts)?;
        let vbase = elem_offset(sm.vertindex, 0, 12)?;
        for j in 0..nv {
            let v = read_vec3(buffer, vbase + j * 12)?;
            studio_bound_vertex(&mut vecmins1, &mut vecmaxs1, &mut counter1, v);
        }
    }

    let nbones = checked_count("numbones", hdr.numbones)?;
    let bone_base = elem_offset(hdr.boneindex, 0, BONE_SIZE)?;
    let mut bones: Vec<Bone> = Vec::with_capacity(nbones);
    for i in 0..nbones {
        bones.push(parse_bone(buffer, bone_base + i * BONE_SIZE)?);
    }

    let nseq = checked_count("numseq", hdr.numseq)?;
    let seq_base = elem_offset(hdr.seqindex, 0, SEQDESC_SIZE)?;
    for i in 0..nseq {
        let sq = parse_seq_desc(buffer, seq_base + i * SEQDESC_SIZE)?;
        let anim_base = usize::try_from(sq.animindex).map_err(|_| {
            StudioError::IndexOutOfRange {
                index: sq.animindex,
                count: 0,
            }
        })?;
        let nframes = checked_count("numframes", sq.numframes)?;
        for bone in &bones {
            for k in 0..nframes {
                let pos = studio_calc_bone_position(
                    k as i32,
                    0.0,
                    bone,
                    buffer,
                    anim_base + bones.iter().position(|b| std::ptr::eq(b, bone)).unwrap_or(0) * ANIM_SIZE,
                    None,
                )?;
                studio_bound_vertex(&mut vecmins2, &mut vecmaxs2, &mut counter2, pos);
            }
        }
        studio_accumulate_bone_verts(
            &mut vecmins1,
            &mut vecmaxs1,
            &mut counter1,
            &mut vecmins2,
            &mut vecmaxs2,
            &mut counter2,
        );
    }
    Ok((vecmins1, vecmaxs1))
}

/// Mod_GetStudioBounds: имя должно содержать "models" и ".mdl",
/// файл обязан начинаться с IDSTUDIOHEADER.
pub fn get_studio_bounds(
    name: &str,
    source: &dyn ByteSource,
) -> Result<Option<(Vec3, Vec3)>, StudioError> {
    if !name.contains("models") || !name.contains(".mdl") {
        return Ok(None);
    }
    let mut buf = match source.load_file(name) {
        Ok(b) => b,
        Err(_) => return Ok(None),
    };
    if buf.is_empty() {
        return Ok(None);
    }
    if read_u32_le(&buf, 0)? == IDSTUDIOHEADER {
        let bounds = studio_compute_bounds(&mut buf)?;
        Ok(Some(bounds))
    } else {
        Ok(None)
    }
}

// ---------------------------------------------------------------------------
// Big-endian swap (Mod_StudioBigEndian, XASH_BIG_ENDIAN)
// ---------------------------------------------------------------------------

fn swap_i32_range(buf: &mut [u8], start: usize, end: usize) -> Result<(), StudioError> {
    let mut off = start;
    while off < end {
        let b = slice_at(buf, off, 4)?;
        let tmp = [b[3], b[2], b[1], b[0]];
        buf[off..off + 4].copy_from_slice(&tmp);
        off += 4;
    }
    Ok(())
}

fn swap_i16_range(buf: &mut [u8], start: usize, end: usize) -> Result<(), StudioError> {
    let mut off = start;
    while off < end {
        let b = slice_at(buf, off, 2)?;
        let tmp = [b[1], b[0]];
        buf[off..off + 2].copy_from_slice(&tmp);
        off += 2;
    }
    Ok(())
}

/// Свап одной anim-таблицы (numbones*numblends записей) в буфере.
fn swap_anim_table(
    buf: &mut [u8],
    base: usize,
    total_anim: i32,
    numframes: i32,
) -> Result<(), StudioError> {
    if total_anim <= 0 {
        return Ok(());
    }
    let mut panim_pos = base;
    for _ in 0..total_anim {
        swap_i16_range(buf, panim_pos, panim_pos + ANIM_SIZE)?;
        let offsets: [u16; 6] = std::array::from_fn(|k| read_be_u16(buf, panim_pos + k * 2).unwrap_or(0));
        for off in offsets {
            if off == 0 {
                continue;
            }
            let base2 = panim_pos + off as usize;
            let mut swapped = [false; 512];
            let mut tryswap = |buf: &mut [u8], elem_pos: usize, base2: usize, swapped: &mut [bool; 512]| -> Result<(), StudioError> {
                let idx = (elem_pos - base2) / 2;
                if idx < 512 && !swapped[idx] {
                    swap_i16_range(buf, elem_pos, elem_pos + 2)?;
                    swapped[idx] = true;
                }
                Ok(())
            };
            let mut frame = 0i32;
            loop {
                if !(frame < numframes - 1 || frame == 0) {
                    break;
                }
                let (cur, f) = anim_seek(buf, base2, frame)?;
                let (valid, total) = anim_num(buf, cur)?;
                if valid > f {
                    if valid > f + 1 {
                        tryswap(buf, cur + (f + 1) as usize * 2, base2, &mut swapped)?;
                        tryswap(buf, cur + (f + 2) as usize * 2, base2, &mut swapped)?;
                    } else {
                        tryswap(buf, cur + (f + 1) as usize * 2, base2, &mut swapped)?;
                    }
                } else if total <= f + 1 {
                    tryswap(buf, cur + valid as usize * 2, base2, &mut swapped)?;
                    tryswap(buf, cur + (valid + 2) as usize * 2, base2, &mut swapped)?;
                } else {
                    tryswap(buf, cur + valid as usize * 2, base2, &mut swapped)?;
                }
                frame += 1;
            }
            let _ = &mut tryswap;
        }
        panim_pos += ANIM_SIZE;
    }
    Ok(())
}

/// Mod_StudioBigEndian для главного буфера (вариант model==NULL:
/// anim-таблицы seqgroup>0 пропускаются — их свапает StudioModel::big_endian).
pub fn studio_big_endian_bytes(buf: &mut [u8]) -> Result<(), StudioError> {
    if buf.len() < 8 {
        return Ok(());
    }
    let hdr = parse_header(buf)?;
    if hdr.ident as u32 != IDSTUDIOHEADER {
        return Ok(());
    }
    // ident + length
    swap_i32_range(buf, 0, 8)?;
    // SWAP_INTS(studiohdr_t, eyeposition): всё от eyeposition (76) до конца.
    swap_i32_range(buf, 76, STUDIOHDR_SIZE)?;

    let nbones = checked_count("numbones", hdr.numbones)?;
    for j in 0..nbones {
        let pos = elem_offset(hdr.boneindex, 0, BONE_SIZE)? + j * BONE_SIZE;
        swap_i32_range(buf, pos + 32, pos + BONE_SIZE)?; // from parent
    }
    let nbc = checked_count("numbonecontrollers", hdr.numbonecontrollers)?;
    for j in 0..nbc {
        let pos = elem_offset(hdr.bonecontrollerindex, 0, BONE_CONTROLLER_SIZE)?
            + j * BONE_CONTROLLER_SIZE;
        swap_i32_range(buf, pos, pos + BONE_CONTROLLER_SIZE)?;
    }
    let nhb = checked_count("numhitboxes", hdr.numhitboxes)?;
    for j in 0..nhb {
        let pos = elem_offset(hdr.hitboxindex, 0, BBOX_SIZE)? + j * BBOX_SIZE;
        swap_i32_range(buf, pos, pos + BBOX_SIZE)?;
    }
    let ntex = checked_count("numtextures", hdr.numtextures)?;
    for j in 0..ntex {
        let pos = elem_offset(hdr.textureindex, 0, TEXTURE_SIZE)? + j * TEXTURE_SIZE;
        swap_i32_range(buf, pos + 64, pos + TEXTURE_SIZE)?; // from flags
    }

    let nseq = checked_count("numseq", hdr.numseq)?;
    for (j, _) in (0..nseq).enumerate() {
        let seq_pos = elem_offset(hdr.seqindex, 0, SEQDESC_SIZE)? + j * SEQDESC_SIZE;
        let sq = parse_seq_desc(buf, seq_pos)?;
        swap_i32_range(buf, seq_pos + 32, seq_pos + SEQDESC_SIZE)?; // from fps
        // pivots: в оригинале внутри k-цикла используется *j (индекс
        // последовательности), а не k — баг повторён дословно: один и
        // тот же pivot свапается numpivots раз.
        let npiv = sq.numpivots.max(0) as usize;
        for _k in 0..npiv {
            let pos = elem_offset(sq.pivotindex, 0, PIVOT_SIZE)? + j * PIVOT_SIZE;
            swap_i32_range(buf, pos, pos + PIVOT_SIZE)?;
        }
        if sq.seqgroup == 0 {
            swap_anim_table(buf, sq.animindex.max(0) as usize, hdr.numbones * sq.numblends, sq.numframes)?;
        }
        // seqgroup != 0 + model==NULL -> continue в оригинале; с моделью
        // это делает StudioModel::big_endian до главного свапа.
    }

    let nsg = checked_count("numseqgroups", hdr.numseqgroups)?;
    for j in 0..nsg {
        let pos = elem_offset(hdr.seqgroupindex, 0, SEQGROUP_SIZE)? + j * SEQGROUP_SIZE;
        swap_i32_range(buf, pos + 96, pos + SEQGROUP_SIZE)?; // from data
    }

    let npart = checked_count("numbodyparts", hdr.numbodyparts)?;
    for j in 0..npart {
        let bp_pos = elem_offset(hdr.bodypartindex, 0, BODY_PART_SIZE)? + j * BODY_PART_SIZE;
        let bp = parse_body_part(buf, bp_pos)?;
        swap_i32_range(buf, bp_pos + 64, bp_pos + BODY_PART_SIZE)?; // from nummodels
        let nmod = checked_count("nummodels", bp.nummodels)?;
        for k in 0..nmod {
            let sm_pos = elem_offset(bp.modelindex, 0, SUBMODEL_SIZE)? + k * SUBMODEL_SIZE;
            let sm = parse_sub_model(buf, sm_pos)?;
            swap_i32_range(buf, sm_pos + 64, sm_pos + SUBMODEL_SIZE)?; // from type
            let nv = sm.numverts.max(0) as usize;
            let vbase = sm.vertindex.max(0) as usize;
            for m in 0..nv * 3 {
                swap_i32_range(buf, vbase + m * 4, vbase + m * 4 + 4)?;
            }
            let nn = sm.numnorms.max(0) as usize;
            let nbase = sm.normindex.max(0) as usize;
            for m in 0..nn * 3 {
                swap_i32_range(buf, nbase + m * 4, nbase + m * 4 + 4)?;
            }
            let nmesh = sm.nummesh.max(0) as usize;
            for m in 0..nmesh {
                let mesh_pos = elem_offset(sm.meshindex, 0, MESH_SIZE)? + m * MESH_SIZE;
                let mesh = parse_mesh(buf, mesh_pos)?;
                swap_i32_range(buf, mesh_pos, mesh_pos + MESH_SIZE)?; // from numtris
                let mut tpos = mesh.triindex.max(0) as usize;
                loop {
                    let v = read_i16_le(buf, tpos)?;
                    if v == 0 {
                        break;
                    }
                    swap_i16_range(buf, tpos, tpos + 2)?;
                    tpos += 2;
                    let cnt = (v as i32).abs() * 4;
                    for _ in 0..cnt {
                        swap_i16_range(buf, tpos, tpos + 2)?;
                        tpos += 2;
                    }
                }
            }
        }
    }

    let natt = checked_count("numattachments", hdr.numattachments)?;
    for j in 0..natt {
        let pos = elem_offset(hdr.attachmentindex, 0, ATTACHMENT_SIZE)? + j * ATTACHMENT_SIZE;
        swap_i32_range(buf, pos + 32, pos + ATTACHMENT_SIZE)?; // from type
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Blending API (gBlendAPI / gStudioAPI / Mod_InitStudioAPI / ResetStudioAPI)
// ---------------------------------------------------------------------------

/// dedup: `sv_blending_interface_t` (builtin-вариант ведёт себя как
/// StudioContext::setup_bones — это и есть gBlendAPI оригинала).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlendingInterface {
    pub version: i32,
}

pub const BUILTIN_BLENDING_INTERFACE: BlendingInterface = BlendingInterface {
    version: SV_BLENDING_INTERFACE_VERSION,
};

/// dedup: `cache_user_t` (com_model.h: один `void *data` — extradata).
/// В безопасном порте `data` владеет байтами напрямую; эвикции мемпула
/// у owned-`Vec` нет, поэтому [`CacheUser::cache_check`] отдаёт данные
/// ровно пока они непусты (C: `Cache_Check` -> NULL при `!c->data` или
/// выгруженном блоке пула).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CacheUser {
    pub data: Vec<u8>,
}

impl CacheUser {
    pub fn new() -> Self {
        Self::default()
    }

    /// `Mod_CacheCheck(cu)`: данные кэша или None, если блок пуст.
    pub fn cache_check(&self) -> Option<&[u8]> {
        mod_cache_check(self)
    }

    /// `Mod_LoadCacheFile(path, cu)`: нормализует путь и грузит файл
    /// через `source` в `data`; при неудаче `data` не трогается (C:
    /// лог design-error + return), возвращает false.
    pub fn load_cache_file(&mut self, path: &str, source: &dyn ByteSource) -> bool {
        mod_load_cache_file(path, self, source)
    }
}

/// Mod_Calloc (engine/common/model.c): number<=0 или size==0 -> None
/// (C: NULL); иначе нулевой блок на number*size байт.
pub fn mod_calloc(number: i32, size: usize) -> Option<CacheUser> {
    if number <= 0 || size == 0 {
        return None;
    }
    let total = usize::try_from(number).ok()?.checked_mul(size)?;
    Some(CacheUser {
        data: vec![0u8; total],
    })
}

/// Mod_CacheCheck: пустой блок -> None, иначе его байты (см. [`CacheUser`]).
pub fn mod_cache_check(c: &CacheUser) -> Option<&[u8]> {
    if c.data.is_empty() {
        None
    } else {
        Some(&c.data)
    }
}

/// Нормализация пути Mod_LoadCacheFile дословно как в C: выкинуть
/// символы `!`, `\` -> `/`, регистр в lowercase.
pub fn normalize_cache_path(filename: &str) -> String {
    filename
        .chars()
        .filter(|&c| c != '!')
        .map(|c| {
            if c == '\\' {
                '/'
            } else {
                c.to_ascii_lowercase()
            }
        })
        .collect()
}

/// Mod_LoadCacheFile (engine/common/model.c): пустой путь — no-op,
/// файл грузится по нормализованному имени (см. [`normalize_cache_path`]),
/// пустой/незагруженный результат оставляет `cu` без изменений.
pub fn mod_load_cache_file(filename: &str, cu: &mut CacheUser, source: &dyn ByteSource) -> bool {
    if filename.is_empty() {
        return false;
    }
    let name = normalize_cache_path(filename);
    if name.is_empty() {
        return false;
    }
    match source.load_file(&name) {
        Ok(buf) if !buf.is_empty() => {
            cu.data = buf;
            true
        }
        _ => false,
    }
}

/// Mod_Extradata (engine/common/model.c): для студийной модели —
/// её сырой буфер (C: `mod->cache.data` при `mod->type == mod_studio`),
/// для не-студийной — None.
pub fn mod_extradata(model: &StudioModel) -> Option<&[u8]> {
    if model.hdr.ident as u32 == IDSTUDIOHEADER {
        Some(&model.data)
    } else {
        None
    }
}

/// Сигнатуры таблицы [`ServerStudioApi`] (C: `server_studio_api_t`).
pub type ModCallocFn = fn(i32, usize) -> Option<CacheUser>;
pub type CacheCheckFn = for<'a> fn(&'a CacheUser) -> Option<&'a [u8]>;
pub type LoadCacheFileFn = fn(&str, &mut CacheUser, &dyn ByteSource) -> bool;
pub type ModExtradataFn = for<'a> fn(&'a StudioModel) -> Option<&'a [u8]>;

/// Сигнатура builtin `SV_StudioSetupBones`
/// (C: `sv_blending_interface_t::SV_StudioSetupBones`).
pub type StudioSetupBonesFn = fn(
    &mut StudioContext,
    &mut StudioModel,
    &dyn ByteSource,
    f32,
    i32,
    Vec3,
    Vec3,
    &[u8],
    &[u8],
    i32,
) -> Result<(), StudioError>;

/// Builtin-реализация `SV_StudioSetupBones` (gBlendAPI оригинала):
/// делегирует в [`StudioContext::setup_bones`].
#[allow(clippy::too_many_arguments)]
pub fn sv_studio_setup_bones(
    ctx: &mut StudioContext,
    model: &mut StudioModel,
    source: &dyn ByteSource,
    frame: f32,
    sequence: i32,
    angles: Vec3,
    origin: Vec3,
    pcontroller: &[u8],
    pblending: &[u8],
    i_bone: i32,
) -> Result<(), StudioError> {
    ctx.setup_bones(
        model, source, frame, sequence, angles, origin, pcontroller, pblending, i_bone,
    )
}

pub const BUILTIN_STUDIO_SETUP_BONES: StudioSetupBonesFn = sv_studio_setup_bones;

/// dedup: `server_studio_api_t` (r_studioint.h) — таблица engine-колбэков
/// `gStudioAPI` оригинала: аллокатор/кэш студийных данных движка,
/// передаваемая game-dll при регистрации blending-интерфейса.
/// Реализации — [`mod_calloc`]/[`mod_cache_check`]/
/// [`mod_load_cache_file`]/[`mod_extradata`] из этого же порта.
#[allow(non_snake_case)]
#[derive(Clone, Copy, Debug)]
pub struct ServerStudioApi {
    pub version: i32,
    pub Mem_Calloc: ModCallocFn,
    pub Cache_Check: CacheCheckFn,
    pub LoadCacheFile: LoadCacheFileFn,
    pub Mod_Extradata: ModExtradataFn,
}

impl ServerStudioApi {
    /// Таблица `gStudioAPI` оригинала прямым присвоением fn-указателей
    /// на реализации этого крейта (C: статическая инициализация
    /// `{Mod_Calloc, Mod_CacheCheck, Mod_LoadCacheFile, Mod_Extradata}`).
    pub fn new() -> Self {
        ServerStudioApi {
            version: SV_BLENDING_INTERFACE_VERSION,
            Mem_Calloc: mod_calloc,
            Cache_Check: mod_cache_check,
            LoadCacheFile: mod_load_cache_file,
            Mod_Extradata: mod_extradata,
        }
    }

    /// Вызов через таблицу: `Mem_Calloc(number, size)`.
    pub fn calloc(&self, number: i32, size: usize) -> Option<CacheUser> {
        (self.Mem_Calloc)(number, size)
    }

    /// Вызов через таблицу: `Cache_Check(cu)`.
    pub fn cache_check<'a>(&self, cu: &'a CacheUser) -> Option<&'a [u8]> {
        (self.Cache_Check)(cu)
    }

    /// Вызов через таблицу: `LoadCacheFile(path, cu)` поверх `source`.
    pub fn load_cache_file(
        &self,
        path: &str,
        cu: &mut CacheUser,
        source: &dyn ByteSource,
    ) -> bool {
        (self.LoadCacheFile)(path, cu, source)
    }

    /// Вызов через таблицу: `Mod_Extradata(model)`.
    pub fn extradata<'a>(&self, model: &'a StudioModel) -> Option<&'a [u8]> {
        (self.Mod_Extradata)(model)
    }
}

impl Default for ServerStudioApi {
    fn default() -> Self {
        Self::new()
    }
}

/// C: `STUDIOAPI Server_GetBlendingInterface` — точка регистрации
/// blending-интерфейса на стороне game-dll (mod_studio.c).
pub type ServerBlendingInterfaceFn =
    fn(i32, &mut Option<BlendingInterface>, &ServerStudioApi) -> bool;

/// Регистрация blending-интерфейса (аналог экспортируемого
/// `Server_GetBlendingInterface`): принимает интерфейс только при
/// совпадении версии и неизменённой таблице engine-колбэков этого
/// крейта; при отказе `iface` не трогается (вызывающий оставляет
/// builtin, как C при неуспешном резолве/хендшейке).
pub fn server_get_blending_interface(
    version: i32,
    iface: &mut Option<BlendingInterface>,
    api: &ServerStudioApi,
) -> bool {
    if version != SV_BLENDING_INTERFACE_VERSION || api.version != version {
        return false;
    }
    if !std::ptr::fn_addr_eq(api.Mem_Calloc, mod_calloc as ModCallocFn)
        || !std::ptr::fn_addr_eq(api.Cache_Check, mod_cache_check as CacheCheckFn)
        || !std::ptr::fn_addr_eq(api.LoadCacheFile, mod_load_cache_file as LoadCacheFileFn)
        || !std::ptr::fn_addr_eq(api.Mod_Extradata, mod_extradata as ModExtradataFn)
    {
        return false;
    }
    *iface = Some(BUILTIN_BLENDING_INTERFACE);
    true
}

/// Mod_InitStudioAPI: регистрация blending-интерфейса. В C —
/// `pBlendAPI = &gBlendAPI`, резолв `Server_GetBlendingInterface`
/// через `Com_GetProcAddress(svgame)`, хендшейк
/// `(SV_BLENDING_INTERFACE_VERSION, &pBlendAPI, &gStudioAPI,
/// &studio_transform, &studio_bones)`, при отказе — откат к builtin.
/// В порте dlopen нет: вместо резолва — прямой fn-указатель на
/// [`server_get_blending_interface`], таблица `gStudioAPI` —
/// [`ServerStudioApi::new`]; fallback — builtin-интерфейс.
pub fn init_studio_api() -> BlendingInterface {
    let server_api = ServerStudioApi::new();
    let mut iface = Some(BUILTIN_BLENDING_INTERFACE);
    let p_blend_iface: ServerBlendingInterfaceFn = server_get_blending_interface;
    if p_blend_iface(SV_BLENDING_INTERFACE_VERSION, &mut iface, &server_api) {
        if let Some(registered) = iface {
            return registered;
        }
    }
    // just restore pointer to builtin function (C)
    BUILTIN_BLENDING_INTERFACE
}

/// Mod_ResetStudioAPI: возврат к builtin-интерфейсу (в C — pBlendAPI=&gBlendAPI;
/// здесь builtin — inherent StudioContext::setup_bones, статика восстанавливать нечего).
pub fn reset_studio_api() -> BlendingInterface {
    BUILTIN_BLENDING_INTERFACE
}

// ---------------------------------------------------------------------------
// Тесты
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MemSource {
        files: HashMap<String, Vec<u8>>,
    }
    impl ByteSource for MemSource {
        fn load_file(&self, path: &str) -> Result<Vec<u8>, StudioError> {
            self.files
                .get(path)
                .cloned()
                .ok_or_else(|| StudioError::LoadFailed(path.to_string()))
        }
    }

    fn put_i32(buf: &mut [u8], off: usize, v: i32) {
        buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn put_f32(buf: &mut [u8], off: usize, v: f32) {
        buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn put_str(buf: &mut [u8], off: usize, s: &str) {
        let b = s.as_bytes();
        buf[off..off + b.len()].copy_from_slice(b);
    }
    fn put_vec3(buf: &mut [u8], off: usize, v: Vec3) {
        put_f32(buf, off, v[0]);
        put_f32(buf, off + 4, v[1]);
        put_f32(buf, off + 8, v[2]);
    }

    // Раскладка тестовой модели (1 кость/контроллер/хитбокс/seq/bodypart):
    // hdr 0..244, bone 244..356, bonecontroller 356..380, hitbox 380..412,
    // seqdesc 412..584, bodypart 584..660, submodel 660..776,
    // verts 776..800 (2 шт), anim 800..812 (offsets = 0).
    fn sample_mdl() -> Vec<u8> {
        let mut buf = vec![0u8; 812];
        put_i32(&mut buf, 0, IDSTUDIOHEADER as i32);
        put_i32(&mut buf, 4, STUDIO_VERSION);
        put_str(&mut buf, 8, "testmdl");
        put_i32(&mut buf, 72, 812);
        // eye/min/max/bb
        put_vec3(&mut buf, 76, [0.0, 0.0, 64.0]);
        put_vec3(&mut buf, 88, [-16.0, -16.0, 0.0]);
        put_vec3(&mut buf, 100, [16.0, 16.0, 72.0]);
        put_vec3(&mut buf, 112, [-32.0, -32.0, -32.0]);
        put_vec3(&mut buf, 124, [32.0, 32.0, 32.0]);
        put_i32(&mut buf, 136, 0); // flags
        put_i32(&mut buf, 140, 1); // numbones
        put_i32(&mut buf, 144, 244);
        put_i32(&mut buf, 148, 1); // numbonecontrollers
        put_i32(&mut buf, 152, 356);
        put_i32(&mut buf, 156, 1); // numhitboxes
        put_i32(&mut buf, 160, 380);
        put_i32(&mut buf, 164, 1); // numseq
        put_i32(&mut buf, 168, 412);
        put_i32(&mut buf, 172, 0); // numseqgroups
        put_i32(&mut buf, 176, 812);
        put_i32(&mut buf, 180, 0); // numtextures
        put_i32(&mut buf, 184, 812);
        put_i32(&mut buf, 188, 812);
        put_i32(&mut buf, 192, 0); // numskinref
        put_i32(&mut buf, 196, 0);
        put_i32(&mut buf, 200, 812);
        put_i32(&mut buf, 204, 1); // numbodyparts
        put_i32(&mut buf, 208, 584);
        put_i32(&mut buf, 212, 0); // numattachments
        put_i32(&mut buf, 216, 812);
        // bone @244
        put_str(&mut buf, 244, "bone0");
        put_i32(&mut buf, 244 + 32, -1);
        for i in 0..6 {
            put_i32(&mut buf, 244 + 40 + i * 4, -1);
            put_f32(&mut buf, 244 + 64 + i * 4, 0.0);
            put_f32(&mut buf, 244 + 88 + i * 4, 1.0);
        }
        // bonecontroller @356: bone0, XR(8), 0..0, rest0, index0
        put_i32(&mut buf, 356, 0);
        put_i32(&mut buf, 360, STUDIO_XR);
        put_f32(&mut buf, 364, 0.0);
        put_f32(&mut buf, 368, 0.0);
        put_i32(&mut buf, 372, 0);
        put_i32(&mut buf, 376, 0);
        // hitbox @380
        put_i32(&mut buf, 380, 0);
        put_i32(&mut buf, 384, 1);
        put_vec3(&mut buf, 388, [-1.0, -2.0, -3.0]);
        put_vec3(&mut buf, 400, [1.0, 2.0, 3.0]);
        // seqdesc @412
        put_str(&mut buf, 412, "idle");
        put_f32(&mut buf, 412 + 32, 30.0);
        put_i32(&mut buf, 412 + 36, STUDIO_LOOPING);
        put_i32(&mut buf, 412 + 56, 10); // numframes
        put_i32(&mut buf, 412 + 120, 1); // numblends
        put_i32(&mut buf, 412 + 124, 800); // animindex
        put_i32(&mut buf, 412 + 156, 0); // seqgroup
        // bodypart @584
        put_str(&mut buf, 584, "body");
        put_i32(&mut buf, 584 + 64, 1); // nummodels
        put_i32(&mut buf, 584 + 72, 660); // modelindex
        // submodel @660
        put_str(&mut buf, 660, "sub");
        put_i32(&mut buf, 660 + 80, 2); // numverts
        put_i32(&mut buf, 660 + 88, 776); // vertindex
        // verts @776
        put_vec3(&mut buf, 776, [-5.0, -6.0, -7.0]);
        put_vec3(&mut buf, 788, [5.0, 6.0, 7.0]);
        // anim @800: offsets нули (12 байт уже нули)
        buf
    }

    #[test]
    fn parse_header_and_tables() {
        let m = StudioModel::parse_with_name(sample_mdl(), "models/test.mdl".into()).unwrap();
        assert_eq!(m.hdr.ident as u32, IDSTUDIOHEADER);
        assert_eq!(m.hdr.name, "testmdl");
        assert_eq!(m.hdr.numbones, 1);
        assert_eq!(m.bones[0].name, "bone0");
        assert_eq!(m.bones[0].parent, -1);
        assert_eq!(m.bone_controllers[0].type_, STUDIO_XR);
        assert_eq!(m.hitboxes[0].group, 1);
        assert_eq!(m.hitboxes[0].bbmax, [1.0, 2.0, 3.0]);
        assert_eq!(m.seqs[0].label, "idle");
        assert_eq!(m.seqs[0].numframes, 10);
        assert_eq!(m.seqs[0].animindex, 800);
        assert_eq!(m.body_parts[0].nummodels, 1);
        let subs = m.sub_models().unwrap();
        assert_eq!(subs.len(), 1);
        assert_eq!(subs[0].numverts, 2);
        assert_eq!(subs[0].vertindex, 776);
    }

    #[test]
    fn bad_ident_rejected() {
        let mut b = sample_mdl();
        put_i32(&mut b, 0, 0x1234);
        assert!(matches!(
            StudioModel::parse(b),
            Err(StudioError::BadIdent(_))
        ));
    }

    #[test]
    fn setup_bones_identity() {
        let src = MemSource::default();
        let mut m = StudioModel::parse_with_name(sample_mdl(), "models/test.mdl".into()).unwrap();
        let mut ctx = StudioContext::new();
        ctx.setup_bones(
            &mut m,
            &src,
            0.0,
            0,
            [0.0, 0.0, 0.0],
            [10.0, 20.0, 30.0],
            &[0, 0, 0, 0],
            &[0, 0],
            -1,
        )
        .unwrap();
        assert_eq!(
            ctx.bones[0],
            [
                [1.0, 0.0, 0.0, 10.0],
                [0.0, 1.0, 0.0, 20.0],
                [0.0, 0.0, 1.0, 30.0]
            ]
        );
        assert_eq!(ctx.transform[0][3], 10.0);
    }

    #[test]
    fn estimate_frame_looping_and_clamp() {
        let mut sq = SeqDesc::default();
        sq.numframes = 11;
        sq.flags = STUDIO_LOOPING;
        // frame 256 -> f=10 -> wrap к 0
        assert_eq!(studio_estimate_frame(256.0, &sq), 0.0);
        assert_eq!(studio_estimate_frame(128.0, &sq), 5.0);
        sq.flags = 0;
        let v = studio_estimate_frame(999.0, &sq);
        assert!((v - (11.0 - 1.001)).abs() < 0.001, "v={v}");
        sq.numframes = 1;
        assert_eq!(studio_estimate_frame(100.0, &sq), 0.0);
    }

    #[test]
    fn calc_adj_and_position() {
        let mut adj = [0.0f32; MAXSTUDIOCONTROLLERS];
        let ctrls = vec![BoneController {
            bone: 0,
            type_: STUDIO_X,
            start: -10.0,
            end: 10.0,
            rest: 0,
            index: 0,
        }];
        studio_calc_bone_adj(&mut adj, &ctrls, &[255, 0, 0, 0]);
        assert_eq!(adj[0], 10.0);
        // mouth пропускается
        let ctrls2 = vec![BoneController {
            index: STUDIO_MOUTH,
            type_: STUDIO_X,
            start: 5.0,
            end: 5.0,
            ..Default::default()
        }];
        let mut adj2 = [0.0f32; MAXSTUDIOCONTROLLERS];
        studio_calc_bone_adj(&mut adj2, &ctrls2, &[255; 8]);
        assert_eq!(adj2[0], 0.0);
    }

    #[test]
    fn slerp_and_quaternion() {
        let q = angle_quaternion([0.0, 0.0, 0.0]);
        assert_eq!(q, [0.0, 0.0, 0.0, 1.0]);
        let mut q1 = vec![q];
        let mut p1 = vec![[0.0f32; 3]];
        let q2 = vec![q];
        let p2 = vec![[4.0f32, 0.0, 0.0]];
        studio_slerp_bones(&mut q1, &mut p1, &q2, &p2, 0.25, 1);
        assert_eq!(p1[0], [1.0, 0.0, 0.0]);
    }

    #[test]
    fn hull_init_and_planes() {
        let mut ctx = StudioContext::new();
        ctx.init_studio_hull();
        assert!(ctx.initialized);
        assert_eq!(ctx.clipnodes[0].children, [CONTENTS_EMPTY, 1]);
        assert_eq!(ctx.clipnodes[5].children[0], CONTENTS_SOLID);
        assert_eq!(ctx.hulls[3].plane_offset, 18);
        assert_eq!(ctx.hulls[3].lastclipnode, 5);
        // повторный вызов — no-op
        ctx.init_studio_hull();
        assert_eq!(ctx.hulls[3].plane_offset, 18);

        let src = MemSource::default();
        let mut m = StudioModel::parse(sample_mdl()).unwrap();
        let n = ctx
            .hull_for_studio(
                &mut m,
                &src,
                7,
                0.0,
                0,
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                &[0, 0, 0, 0],
                &[0, 0],
                &HullOptions::default(),
            )
            .unwrap();
        assert_eq!(n, 1);
        assert_eq!(ctx.hull_hitgroup[0], 1);
        assert_eq!(ctx.planes[0].type_, 5);
        assert_eq!(ctx.planes[0].dist, 1.0); // bbmax[0]
        assert_eq!(ctx.planes[1].dist, -1.0); // bbmin[0]
        // второй вызов — из кэша
        let n2 = ctx
            .hull_for_studio(
                &mut m,
                &src,
                7,
                0.0,
                0,
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                &[0, 0, 0, 0],
                &[0, 0],
                &HullOptions::default(),
            )
            .unwrap();
        assert_eq!(n2, 1);
    }

    #[test]
    fn compute_bounds_from_verts() {
        let mut b = sample_mdl();
        let (mins, maxs) = studio_compute_bounds(&mut b).unwrap();
        assert_eq!(mins, [-5.0, -6.0, -7.0]);
        assert_eq!(maxs, [5.0, 6.0, 7.0]);

        let mut src = MemSource::default();
        src.files
            .insert("models/test.mdl".to_string(), sample_mdl());
        let got = get_studio_bounds("models/test.mdl", &src).unwrap().unwrap();
        assert_eq!(got, (mins, maxs));
        assert!(get_studio_bounds("other/test.mdl", &src).unwrap().is_none());
        assert!(get_studio_bounds("models/test.txt", &src).unwrap().is_none());
    }

    #[test]
    fn seqgroup_path_and_anim_location() {
        assert_eq!(fs_file_base("models/player/barney.mdl"), "barney");
        assert_eq!(fs_file_base("barney"), "barney");
        assert_eq!(fs_extract_file_path("models/player/barney.mdl"), "models/player");
        assert_eq!(fs_extract_file_path("barney.mdl"), "");
        assert_eq!(
            seqgroup_file_path("models/player/barney.mdl", 1),
            "models/player/barney01.mdl"
        );
        assert_eq!(seqgroup_file_path("barney.mdl", 12), "/barney12.mdl");

        // seqgroup==0 -> главный буфер
        let src = MemSource::default();
        let mut m = StudioModel::parse(sample_mdl()).unwrap();
        let (g, base) = m.anim_location(0, &src).unwrap();
        assert_eq!(g, None);
        assert_eq!(base, 800);
    }

    #[test]
    fn big_endian_swaps_header() {
        let mut b = sample_mdl();
        studio_big_endian_bytes(&mut b).unwrap();
        // version 10 LE [10,0,0,0] -> BE [0,0,0,10]
        assert_eq!(&b[4..8], &[0, 0, 0, 10]);
        // ident также свапнут
        assert_eq!(read_be_u16(&b, 0).unwrap(), (IDSTUDIOHEADER >> 16) as u16);
        // bonecontroller type @356+4: 8 -> [0,0,0,8]
        assert_eq!(&b[360..364], &[0, 0, 0, 8]);
    }

    #[test]
    fn attach_and_bone_position_guards() {
        let src = MemSource::default();
        let mut m = StudioModel::parse(sample_mdl()).unwrap();
        let mut ctx = StudioContext::new();
        // attachments=0 -> None
        assert!(ctx
            .get_attachment(&mut m, &src, &EntState::default(), 0, true, true, true, false)
            .unwrap()
            .is_none());
        let ent = EntState {
            frame: 0.0,
            sequence: 0,
            origin: [1.0, 2.0, 3.0],
            ..Default::default()
        };
        let got = ctx
            .get_bone_position(&mut m, &src, &ent, 0, true, true)
            .unwrap()
            .unwrap();
        assert_eq!(got.0, Some([1.0, 2.0, 3.0]));
        assert_eq!(got.1, Some([0.0, 0.0, 0.0]));
    }

    #[test]
    fn server_studio_api_table_and_cache_ops() {
        let api = ServerStudioApi::new();
        assert_eq!(api.version, SV_BLENDING_INTERFACE_VERSION);
        assert!(std::ptr::fn_addr_eq(
            api.Mem_Calloc,
            mod_calloc as ModCallocFn
        ));
        assert!(std::ptr::fn_addr_eq(
            api.Cache_Check,
            mod_cache_check as CacheCheckFn
        ));
        assert!(std::ptr::fn_addr_eq(
            api.LoadCacheFile,
            mod_load_cache_file as LoadCacheFileFn
        ));
        assert!(std::ptr::fn_addr_eq(
            api.Mod_Extradata,
            mod_extradata as ModExtradataFn
        ));
        let dflt = ServerStudioApi::default();
        assert_eq!(dflt.version, api.version);
        assert!(std::ptr::fn_addr_eq(dflt.Mem_Calloc, api.Mem_Calloc));
        assert!(std::ptr::fn_addr_eq(dflt.Cache_Check, api.Cache_Check));
        assert!(std::ptr::fn_addr_eq(
            dflt.LoadCacheFile,
            api.LoadCacheFile
        ));
        assert!(std::ptr::fn_addr_eq(
            dflt.Mod_Extradata,
            api.Mod_Extradata
        ));

        // Mod_Calloc: number<=0/size==0 -> None, иначе нулевой блок.
        assert!(api.calloc(0, 4).is_none());
        assert!(api.calloc(-1, 4).is_none());
        assert!(api.calloc(2, 0).is_none());
        let cu = api.calloc(2, 3).unwrap();
        assert_eq!(cu.data, vec![0u8; 6]);
        assert_eq!(api.cache_check(&cu), Some(&[0u8; 6][..]));
        // Cache_Check на пустом блоке -> None (C: !c->data -> NULL).
        assert_eq!(api.cache_check(&CacheUser::new()), None);
        assert_eq!(CacheUser::default().cache_check(), None);

        // Mod_LoadCacheFile: путь нормализуется ('!' срезан, '\'->'/',
        // lowercase) как в C; неудача оставляет данные без изменений.
        let mut src = MemSource::default();
        src.files
            .insert("models/obj.mdl".to_string(), b"seqdata".to_vec());
        let mut cu2 = CacheUser::new();
        assert!(cu2.load_cache_file("!Models\\OBJ.mdl", &src));
        assert_eq!(cu2.data, b"seqdata");
        assert!(api.load_cache_file("models/obj.mdl", &mut cu2, &src));
        let keep = cu2.data.clone();
        assert!(!cu2.load_cache_file("models/missing.mdl", &src));
        assert!(!cu2.load_cache_file("", &src));
        assert_eq!(cu2.data, keep);

        // Mod_Extradata: студийная модель -> её сырой буфер.
        let m = StudioModel::parse(sample_mdl()).unwrap();
        assert_eq!(api.extradata(&m).unwrap().len(), 812);
        assert_eq!(mod_extradata(&m), Some(&m.data[..]));
    }

    #[test]
    fn fs_byte_source_reads_real_file() {
        let dir = std::env::temp_dir().join(format!(
            "w2b053-fs-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("data.bin"), b"real-bytes").unwrap();
        let src = FsByteSource::new(&dir);
        assert_eq!(src.load_file("data.bin").unwrap(), b"real-bytes");
        assert!(matches!(
            src.load_file("missing.bin"),
            Err(StudioError::LoadFailed(_))
        ));
        // LoadCacheFile поверх std::fs-источника.
        let mut cu = CacheUser::new();
        assert!(cu.load_cache_file("data.bin", &src));
        assert_eq!(cu.data, b"real-bytes");
        std::fs::remove_file(dir.join("data.bin")).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn init_and_reset_studio_api() {
        let api = ServerStudioApi::new();

        // Чужая версия / подменённая таблица -> отказ, iface не тронут.
        let mut iface = None;
        assert!(!server_get_blending_interface(
            SV_BLENDING_INTERFACE_VERSION + 1,
            &mut iface,
            &api
        ));
        assert_eq!(iface, None);
        let mut bad = api;
        bad.Mem_Calloc = |_, _| None;
        assert!(!server_get_blending_interface(
            SV_BLENDING_INTERFACE_VERSION,
            &mut iface,
            &bad
        ));
        assert_eq!(iface, None);

        // Корректный хендшейк регистрирует builtin-интерфейс.
        assert!(server_get_blending_interface(
            SV_BLENDING_INTERFACE_VERSION,
            &mut iface,
            &api
        ));
        assert_eq!(iface, Some(BUILTIN_BLENDING_INTERFACE));

        // Mod_InitStudioAPI / Mod_ResetStudioAPI -> builtin (ver == 1).
        let init = init_studio_api();
        assert_eq!(init, BUILTIN_BLENDING_INTERFACE);
        assert_eq!(init.version, SV_BLENDING_INTERFACE_VERSION);
        assert_eq!(reset_studio_api(), BUILTIN_BLENDING_INTERFACE);

        // Builtin fn-указатель SV_StudioSetupBones реально работает.
        let src = MemSource::default();
        let mut m = StudioModel::parse_with_name(sample_mdl(), "models/test.mdl".into()).unwrap();
        let mut ctx = StudioContext::new();
        let setup_bones: StudioSetupBonesFn = BUILTIN_STUDIO_SETUP_BONES;
        setup_bones(
            &mut ctx,
            &mut m,
            &src,
            0.0,
            0,
            [0.0, 0.0, 0.0],
            [10.0, 20.0, 30.0],
            &[0, 0, 0, 0],
            &[0, 0],
            -1,
        )
        .unwrap();
        assert_eq!(ctx.bones[0][0][3], 10.0);
        assert_eq!(ctx.bones[0][1][3], 20.0);
    }
}
