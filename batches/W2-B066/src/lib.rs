//! Port of `xash3d/engine/server/sv_custom.c` (368 lines) — server
//! customization / resource precache list handling.
//!
//! PASS 1 scope:
//! * Pure resource-list logic is implemented for real: creating and
//!   de-duplicating customizations, clearing the list, consistency-list
//!   lookup/transfer bookkeeping, and the `svc_customization` /
//!   consistency bit-sequence layout (over a [`BitWriter`] trait).
//! * FS / HPAK / MD5 / model-bounds / game-DLL / bit-buffer backends are
//!   local traits marked `dedup` (shared with the rest of the engine
//!   port). Trait defaults are neutral (missing file = `None`, digest =
//!   `[0; 16]`, game hook = no-op, bit writes dropped); concrete real
//!   backends are provided below: [`FsResourceSource`] (std::fs + a real
//!   HPAK reader), [`FsConsistencyOps`] (std::fs + [`md5_bytes`]),
//!   [`VecBitWriter`] (LSB-first, mirrors `net_buffer.c`), and
//!   [`NoopGameHooks`]. Studio bounds still come from the mod_studio
//!   backend through [`ConsistencyOps::studio_bounds`] (default `None`,
//!   which surfaces as the C `Host_Error` path).
//! * `CustomDecal_Init` / `CustomDecal_Validate` are bare stubs in the
//!   C original (return `0` / `NULL`). That is ported
//!   faithfully as the default [`CStubCustomDecalOps`]; a real WAD decal
//!   parser can be supplied later through the same trait.
//!
//! Faithful quirks preserved from the C code:
//! * `SV_CreateCustomization` tests `flags & RES_CUSTOM` (value 4) against
//!   the `FCUST_*` creation flags — this aliases `FCUST_IGNOREINIT`.
//!   The branch is empty in C and is kept empty here.
//! * When `FCUST_FROMHPAK` is set and the HPAK lookup succeeds, the `else`
//!   branch (filesystem load + custom-decal validation/init) is skipped
//!   entirely.
//! * A missing file (`FS_LoadFile` -> `NULL`) is *not* an error for
//!   non-custom / non-decal resources; only the decal path validates the
//!   buffer (the C stub validator rejects `NULL`).
//! * `SV_ClearCustomizationList` dereferences a NULL `pCur` after its
//!   loop in C (`pCur->pNext = NULL`) and never clears the head node's
//!   `pNext`. That UB is not reproduced; the Rust version drains safely.
//! * `playernum` is a `u8` in `resource_t`, so playernumber `-1` (as used
//!   by `SV_CreateCustomizationList`) wraps to `255`.
//! * Vec3 bounds are `memcpy`d into `rguc_reserved[1..13]` / `[13..25]`;
//!   ported as little-endian `f32` bytes (identical to C on LE hosts).

#![forbid(unsafe_code)]

// ---------------------------------------------------------------------------
// Constants (dedup: custom.h / protocol.h / eiface.h)
// ---------------------------------------------------------------------------

/// `t_sound = 0, t_skin, t_model, t_decal, t_generic, t_eventscript, t_world`
/// — dedup: `custom.h:resourcetype_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ResourceType {
    Sound = 0,
    Skin = 1,
    Model = 2,
    Decal = 3,
    Generic = 4,
    EventScript = 5,
    World = 6,
}

pub const RES_FATALIFMISSING: u8 = 1 << 0;
pub const RES_WASMISSING: u8 = 1 << 1;
pub const RES_CUSTOM: u8 = 1 << 2;
pub const RES_REQUESTED: u8 = 1 << 3;
pub const RES_PRECACHED: u8 = 1 << 4;
pub const RES_ALWAYS: u8 = 1 << 5;
pub const RES_CHECKFILE: u8 = 1 << 7;

/// Local redefinition in sv_custom.c; same bit as [`RES_CHECKFILE`].
pub const RES_CHECK_CONSISTENCY: u8 = 1 << 7;

pub const FCUST_FROMHPAK: u32 = 1 << 0;
pub const FCUST_WIPEDATA: u32 = 1 << 1;
pub const FCUST_IGNOREINIT: u32 = 1 << 2;

/// `protocol.h`: `svc_customization = 45`, `MAX_MODEL_BITS = 11`.
pub const SVC_CUSTOMIZATION: u8 = 45;
pub const MAX_MODEL_BITS: u32 = 11;
pub const MAX_MODELS: usize = 1 << 11;

/// Custom-decal download size window hardcoded in C:
/// `size < 1024 || size > 16384` is a problem.
pub const CUSTOM_DECAL_MIN_SIZE: i32 = 1024;
pub const CUSTOM_DECAL_MAX_SIZE: i32 = 16384;

/// `FORCE_TYPE` from eiface.h (discriminants preserved: stored verbatim
/// in `rguc_reserved[0]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ForceType {
    ExactFile = 0,
    ModelSameBounds = 1,
    ModelSpecifyBounds = 2,
    ModelSpecifyBoundsIfAvail = 3,
}

impl ForceType {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(ForceType::ExactFile),
            1 => Some(ForceType::ModelSameBounds),
            2 => Some(ForceType::ModelSpecifyBounds),
            3 => Some(ForceType::ModelSpecifyBoundsIfAvail),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Minimal types (dedup: custom.h / server.h)
// ---------------------------------------------------------------------------

/// `resource_t` minus the `pNext`/`pPrev` intrusive links (list ownership
/// is modelled with `Vec`/`&[Resource]`). `szFileName[64]` becomes `String`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    pub sz_file_name: String,
    pub type_: ResourceType,
    pub n_index: i32,
    pub n_download_size: i32,
    pub uc_flags: u8,
    pub rguc_md5_hash: [u8; 16],
    pub playernum: u8,
    /// 32 reserved bytes: `[0]` = force_state, `[1..13]` = mins,
    /// `[13..25]` = maxs after consistency transfer (LE f32 bytes).
    pub rguc_reserved: [u8; 32],
}

impl Resource {
    pub fn new(name: impl Into<String>, type_: ResourceType) -> Self {
        Resource {
            sz_file_name: name.into(),
            type_,
            n_index: 0,
            n_download_size: 0,
            uc_flags: 0,
            rguc_md5_hash: [0; 16],
            playernum: 0,
            rguc_reserved: [0; 32],
        }
    }
}

/// Handle to an opened WAD file (`file_t*` in `cachewad_t`). dedup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WadFileHandle {
    pub open: bool,
}

impl WadFileHandle {
    pub fn new() -> Self {
        WadFileHandle { open: true }
    }
    pub fn close(&mut self) {
        self.open = false;
    }
}

impl Default for WadFileHandle {
    fn default() -> Self {
        Self::new()
    }
}

/// `cachewad_t` from sv_custom.c.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheWad {
    pub filename: String,
    pub num_items: i32,
    pub file: Option<WadFileHandle>,
}

impl CacheWad {
    pub fn new(filename: impl Into<String>, num_items: i32) -> Self {
        CacheWad {
            filename: filename.into(),
            num_items,
            file: Some(WadFileHandle::new()),
        }
    }

    /// C: `Mem_Free(wad->filename); FS_Close(wad->file);`
    pub fn close_file(&mut self) {
        self.filename.clear();
        if let Some(f) = &mut self.file {
            f.close();
        }
        self.file = None;
    }
}

/// `customization_t` minus the `pNext` link (the owning
/// [`CustomizationList`] provides ordering).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Customization {
    pub b_in_use: bool,
    pub resource: Resource,
    pub b_translated: bool,
    pub n_user_data1: i32,
    pub n_user_data2: i32,
    pub p_info: Option<CacheWad>,
    pub p_buffer: Option<Vec<u8>>,
}

impl Customization {
    pub fn new(resource: Resource) -> Self {
        Customization {
            b_in_use: false,
            resource,
            b_translated: false,
            n_user_data1: 0,
            n_user_data2: 0,
            p_info: None,
            p_buffer: None,
        }
    }
}

/// Head-sentinel list from C as an owned vec; index 0 is `head->pNext`.
/// Creation prepends, exactly like the C code.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CustomizationList {
    pub entries: Vec<Customization>,
}

impl CustomizationList {
    pub fn new() -> Self {
        CustomizationList { entries: Vec::new() }
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub fn prepend(&mut self, c: Customization) {
        self.entries.insert(0, c);
    }
}

/// `sv_consistency_t`; `name: None` is the NULL terminator of
/// `sv.consistency_files[]`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConsistencyEntry {
    pub name: Option<String>,
    pub force_state: ForceType,
    pub mins: [f32; 3],
    pub maxs: [f32; 3],
}

impl ConsistencyEntry {
    pub fn terminator() -> Self {
        ConsistencyEntry {
            name: None,
            force_state: ForceType::ExactFile,
            mins: [0.0; 3],
            maxs: [0.0; 3],
        }
    }
    pub fn new(name: impl Into<String>, force_state: ForceType) -> Self {
        ConsistencyEntry {
            name: Some(name.into()),
            force_state,
            mins: [0.0; 3],
            maxs: [0.0; 3],
        }
    }
}

// ---------------------------------------------------------------------------
// Backend traits (dedup) — neutral defaults; real concrete backends below
// ---------------------------------------------------------------------------

/// Filesystem + HPAK access (`FS_LoadFile`, `HPAK_GetDataPointer`).
/// Defaults are neutral: no file (`None`), matching the C code paths
/// that tolerate a failed load / HPAK miss without panicking here.
pub trait ResourceSource {
    fn load_file(&self, _file_name: &str) -> Option<Vec<u8>> {
        None
    }
    fn hpak_get_data_pointer(&self, _hpak_name: &str, _resource: &Resource) -> Option<Vec<u8>> {
        None
    }
}

/// `CustomDecal_Init` / `CustomDecal_Validate`.
pub trait CustomDecalOps {
    /// C: `void *CustomDecal_Validate(byte *data, int size)` — non-NULL = ok.
    fn validate(&self, data: Option<&[u8]>, size: i32) -> bool;
    /// C: `int CustomDecal_Init(cachewad_t*, byte*, int size, int playernum)`
    /// — created wad = ok.
    fn init(&self, data: Option<&[u8]>, size: i32, playernum: i32) -> Option<CacheWad>;
}

/// Faithful port of the C decal stubs: validate always fails, init never
/// creates a wad. Every custom decal therefore fails creation, as in C.
#[derive(Debug, Clone, Copy, Default)]
pub struct CStubCustomDecalOps;

impl CustomDecalOps for CStubCustomDecalOps {
    fn validate(&self, _data: Option<&[u8]>, _size: i32) -> bool {
        false
    }
    fn init(&self, _data: Option<&[u8]>, _size: i32, _playernum: i32) -> Option<CacheWad> {
        None
    }
}

/// Game DLL hook `svgame.dllFuncs.pfnPlayerCustomization(edict, pCust)`.
/// (C hook receives a mutable node pointer; Rust passes an immutable
/// reference taken after insertion — documented deviation.)
pub trait GameHooks {
    fn player_customization(&self, _cust: &Customization) {}
}

/// `MD5_HashFile` + `Mod_GetStudioBounds`.
/// Defaults are neutral: zero digest (C leaves the digest untouched when
/// the file cannot be opened and the caller ignores the return value),
/// and `None` bounds (the caller turns that into the C `Host_Error`).
pub trait ConsistencyOps {
    fn hash_file(&self, _path: &str) -> [u8; 16] {
        [0; 16]
    }
    fn studio_bounds(&self, _path: &str) -> Option<([f32; 3], [f32; 3])> {
        None
    }
}

/// Bit-buffer writer (`BF_Write*` family). `write_bits` takes a byte
/// slice, mirroring the C calls with `sizeof(hash)=16` /
/// `sizeof(reserved)=32`.
pub trait BitWriter {
    fn write_one_bit(&mut self, _bit: bool) {}
    fn write_byte(&mut self, _v: u8) {}
    fn write_long(&mut self, _v: i32) {}
    fn write_sbit_long(&mut self, _v: i32, _bits: u32) {}
    fn write_string(&mut self, _s: &str) {}
    fn write_bits(&mut self, _data: &[u8]) {}
}

// ---------------------------------------------------------------------------
// Concrete backends: MD5, std::fs resource/HPAK source, fs consistency ops,
// Vec-backed bit writer, no-op game hooks
// ---------------------------------------------------------------------------

/// RFC 1321 MD5 (zero deps). Used by [`FsConsistencyOps`]; mirrors the
/// `MD5_HashFile` digest the C code stores in `rguc_md5_hash`.
pub fn md5_bytes(data: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1, 0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];
    let (mut a0, mut b0, mut c0, mut d0): (u32, u32, u32, u32) =
        (0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476);

    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for (i, w) in m.iter_mut().enumerate() {
            *w = u32::from_le_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let sum = f
                .wrapping_add(a)
                .wrapping_add(K[i])
                .wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(sum.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..16].copy_from_slice(&d0.to_le_bytes());
    out
}

/// `IDCUSTOMHEADER` — "HPAK" as a little-endian i32 (`filesystem.h`).
pub const IDCUSTOM_HEADER: u32 =
    (b'K' as u32) << 24 | (b'A' as u32) << 16 | (b'P' as u32) << 8 | b'H' as u32;
/// `IDCUSTOM_VERSION`.
pub const IDCUSTOM_VERSION: i32 = 1;
/// `MAX_FILES_IN_WAD`.
pub const HPAK_MAX_LUMPS: i32 = 65535;
/// `sizeof(hpak_header_t)`.
pub const HPAK_HEADER_SIZE: usize = 12;
/// Offset of `rgucMD5_hash` inside serialized `resource_t`
/// (64 filename + 4 type + 4 nIndex + 4 nDownloadSize + 1 ucFlags).
pub const HPAK_DIR_MD5_OFFSET: usize = 77;
/// `sizeof(hpak_dir_t)` on a 64-bit build (pointer slots are 8 bytes).
pub const HPAK_DIR_ENTRY_SIZE_64: usize = 152;
/// `sizeof(hpak_dir_t)` on a 32-bit build (pointer slots are 4 bytes).
pub const HPAK_DIR_ENTRY_SIZE_32: usize = 144;

fn resolve_under(root: &std::path::Path, name: &str) -> std::path::PathBuf {
    let p = std::path::Path::new(name);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        root.join(p)
    }
}

/// `FS_StripExtension` + `FS_DefaultExtension(".hpk")` (`hpak.c`):
/// drop the last extension of the last path component, append `.hpk`.
fn hpak_pak_name(filename: &str) -> String {
    let base_end = filename.rfind('/').map(|i| i + 1).unwrap_or(0);
    let stem = match filename[base_end..].rfind('.') {
        Some(rel) if rel > 0 => &filename[..base_end + rel],
        _ => filename,
    };
    format!("{stem}.hpk")
}

/// `HPAK_GetDataPointer` over raw pack bytes: header/count validation and
/// MD5 lookup exactly as in `hpak.c`, but bounds-checked (a corrupt seek /
/// size yields `None` instead of the C unchecked `FS_Read`). The dir-entry
/// size (152 on 64-bit, 144 on 32-bit builds) is auto-detected from the
/// remaining byte count, as in the dedicated HPAK port. A found lump with
/// `size == 0` returns `Some(empty)`, preserving C's "found" result.
pub fn hpak_data_for_hash(pak: &[u8], hash: &[u8; 16]) -> Option<Vec<u8>> {
    if pak.len() < HPAK_HEADER_SIZE {
        return None;
    }
    let ident = u32::from_le_bytes(pak[0..4].try_into().unwrap());
    let version = i32::from_le_bytes(pak[4..8].try_into().unwrap());
    let seek = i32::from_le_bytes(pak[8..12].try_into().unwrap());
    if ident != IDCUSTOM_HEADER || version != IDCUSTOM_VERSION {
        return None;
    }
    if seek < HPAK_HEADER_SIZE as i32 {
        return None;
    }
    let dir_off = seek as usize;
    if dir_off + 4 > pak.len() {
        return None;
    }
    let num_lumps = i32::from_le_bytes(pak[dir_off..dir_off + 4].try_into().unwrap());
    if num_lumps < 1 || num_lumps > HPAK_MAX_LUMPS {
        return None;
    }
    let n = num_lumps as usize;
    let remaining = pak.len() - (dir_off + 4);
    let entry_size = if remaining == n * HPAK_DIR_ENTRY_SIZE_64 {
        HPAK_DIR_ENTRY_SIZE_64
    } else if remaining == n * HPAK_DIR_ENTRY_SIZE_32 {
        HPAK_DIR_ENTRY_SIZE_32
    } else {
        return None;
    };
    let seek_rel = entry_size - 8; // seek i32 then size i32 trail the resource
    for i in 0..n {
        let entry = dir_off + 4 + i * entry_size;
        let md5_off = entry + HPAK_DIR_MD5_OFFSET;
        if pak[md5_off..md5_off + 16] != *hash {
            continue;
        }
        let lump_seek =
            i32::from_le_bytes(pak[entry + seek_rel..entry + seek_rel + 4].try_into().unwrap());
        let size =
            i32::from_le_bytes(pak[entry + seek_rel + 4..entry + seek_rel + 8].try_into().unwrap());
        if lump_seek < 0 || size < 0 {
            return None;
        }
        let start = lump_seek as usize;
        let end = start.checked_add(size as usize)?;
        if end > pak.len() {
            return None;
        }
        return Some(pak[start..end].to_vec());
    }
    None
}

/// Real [`ResourceSource`] over `std::fs`: `FS_LoadFile` becomes a plain
/// read under `root`; `HPAK_GetDataPointer` reads the `.hpk` pack from
/// disk and extracts the lump by resource MD5 (no in-memory queue — that
/// is the hpak.c host queue's job, superseded here by the file lookup).
#[derive(Debug, Clone)]
pub struct FsResourceSource {
    pub root: std::path::PathBuf,
}

impl FsResourceSource {
    pub fn new(root: impl Into<std::path::PathBuf>) -> Self {
        FsResourceSource { root: root.into() }
    }
}

impl ResourceSource for FsResourceSource {
    fn load_file(&self, file_name: &str) -> Option<Vec<u8>> {
        std::fs::read(resolve_under(&self.root, file_name)).ok()
    }

    fn hpak_get_data_pointer(&self, hpak_name: &str, resource: &Resource) -> Option<Vec<u8>> {
        if hpak_name.is_empty() {
            return None;
        }
        let pak = std::fs::read(resolve_under(&self.root, &hpak_pak_name(hpak_name))).ok()?;
        hpak_data_for_hash(&pak, &resource.rguc_md5_hash)
    }
}

/// Real [`ConsistencyOps`] over `std::fs`: `MD5_HashFile` reads the file
/// under `root` and digests it (missing file = `[0; 16]`, as the neutral
/// default). `studio_bounds` intentionally stays at the neutral default
/// (`None`): computing bounds needs the mod_studio bone-position machinery
/// (`Mod_StudioComputeBounds`), which is owned by that backend, not by an
/// FS read — the caller surfaces `None` as the C `Host_Error`.
#[derive(Debug, Clone)]
pub struct FsConsistencyOps {
    pub root: std::path::PathBuf,
}

impl FsConsistencyOps {
    pub fn new(root: impl Into<std::path::PathBuf>) -> Self {
        FsConsistencyOps { root: root.into() }
    }
}

impl ConsistencyOps for FsConsistencyOps {
    fn hash_file(&self, path: &str) -> [u8; 16] {
        match std::fs::read(resolve_under(&self.root, path)) {
            Ok(data) => md5_bytes(&data),
            Err(_) => [0; 16],
        }
    }
}

/// No-op [`GameHooks`]: the neutral default for `pfnPlayerCustomization`
/// when no game DLL is bound.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopGameHooks;

impl GameHooks for NoopGameHooks {}

/// Growable LSB-first bit writer mirroring `net_buffer.c`:
/// `BF_WriteOneBit` sets bit `iCurBit & 7` of the byte at `iCurBit >> 3`;
/// `BF_WriteUBitLongExt` lays value bits LSB-first across the stream;
/// `BF_WriteSBitLong` writes the low `numbits-1` bits first and the sign
/// bit last (negative `v` is encoded as `0x8000_0000 + v`); `BF_WriteByte`
/// is 8 unsigned bits, `BF_WriteLong` is `SBitLong(v, 32)`,
/// `BF_WriteString` writes each byte as `SBitLong((signed char)b, 8)`
/// including the terminating NUL (which reproduces the raw byte);
/// `BF_WriteBits` here takes the byte slice the existing trait/callsites
/// use (`sizeof(hash)`/`sizeof(reserved)` slices), written byte-wise
/// LSB-first — identical bit order to the C dword walker on LE hosts.
/// There is no fixed capacity, hence no overflow flag.
#[derive(Debug, Clone, Default)]
pub struct VecBitWriter {
    data: Vec<u8>,
    cur_bit: usize,
}

impl VecBitWriter {
    pub fn new() -> Self {
        VecBitWriter::default()
    }

    pub fn with_capacity(byte_capacity: usize) -> Self {
        VecBitWriter { data: Vec::with_capacity(byte_capacity), cur_bit: 0 }
    }

    pub fn bits_written(&self) -> usize {
        self.cur_bit
    }

    pub fn is_empty(&self) -> bool {
        self.cur_bit == 0
    }

    /// Bytes written so far, rounded up to whole bytes (unused trailing
    /// bits in the last byte are zero, as in a zeroed C sizebuf).
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.data
    }

    fn push_bit(&mut self, bit: bool) {
        let byte_idx = self.cur_bit >> 3;
        if byte_idx == self.data.len() {
            self.data.push(0);
        }
        if bit {
            self.data[byte_idx] |= 1u8 << (self.cur_bit & 7);
        }
        self.cur_bit += 1;
    }

    fn write_ubits(&mut self, value: u64, numbits: u32) {
        for i in 0..numbits {
            self.push_bit(((value >> i) & 1) == 1);
        }
    }
}

impl BitWriter for VecBitWriter {
    fn write_one_bit(&mut self, bit: bool) {
        self.push_bit(bit);
    }

    fn write_byte(&mut self, v: u8) {
        self.write_ubits(v as u64, 8);
    }

    fn write_long(&mut self, v: i32) {
        self.write_sbit_long(v, 32);
    }

    fn write_sbit_long(&mut self, v: i32, bits: u32) {
        if bits == 0 {
            return;
        }
        if v < 0 {
            self.write_ubits(0x8000_0000u32.wrapping_add(v as u32) as u64, bits - 1);
            self.push_bit(true);
        } else {
            self.write_ubits(v as u64, bits - 1);
            self.push_bit(false);
        }
    }

    fn write_string(&mut self, s: &str) {
        for b in s.bytes().chain(std::iter::once(0)) {
            self.write_sbit_long(b as i8 as i32, 8);
        }
    }

    fn write_bits(&mut self, data: &[u8]) {
        for &b in data {
            self.write_ubits(b as u64, 8);
        }
    }
}

// ---------------------------------------------------------------------------
// SV_CreateCustomization
// ---------------------------------------------------------------------------

/// Out-params of C: `*pCust` (here: index into the list) and `*nLumps`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CreateResult {
    pub success: bool,
    /// Index of the created entry (always 0: C prepends at the head).
    pub index: Option<usize>,
    /// `*nLumps`; only set on the custom-decal success path.
    pub n_lumps: Option<i32>,
}

/// Port of `SV_CreateCustomization`. See module docs for preserved quirks.
pub fn sv_create_customization<S: ResourceSource, D: CustomDecalOps>(
    list: &mut CustomizationList,
    resource: &Resource,
    playernumber: i32,
    flags: u32,
    source: &S,
    decal: &D,
) -> CreateResult {
    let mut p_res = Customization::new(resource.clone());
    let mut found_problem = false;
    let mut n_lumps: Option<i32> = None;

    if resource.n_download_size <= 0 {
        found_problem = true;
    } else {
        p_res.b_in_use = true;

        if (flags & FCUST_FROMHPAK) != 0 {
            // C: `if ((flags & FCUST_FROMHPAK) && !HPAK_GetDataPointer(...))
            //        found_problem = true;`
            //    else { FS_LoadFile + decal handling }
            // A successful HPAK lookup therefore skips the else-branch.
            match source.hpak_get_data_pointer("custom.hpk", resource) {
                Some(data) => p_res.p_buffer = Some(data),
                None => found_problem = true,
            }
        } else {
            // C does not null-check FS_LoadFile here.
            p_res.p_buffer = source.load_file(&resource.sz_file_name);

            if (p_res.resource.uc_flags & RES_CUSTOM) == 0
                || p_res.resource.type_ != ResourceType::Decal
            {
                // break, except we're not in a loop
            } else {
                // u8 field in C: playernumber -1 wraps to 255.
                p_res.resource.playernum = playernumber as u8;

                if !decal.validate(p_res.p_buffer.as_deref(), resource.n_download_size) {
                    found_problem = true;
                } else if (flags & RES_CUSTOM as u32) != 0 {
                    // C bug preserved: RES_CUSTOM (4) tested against the
                    // FCUST_* creation flags (aliases FCUST_IGNOREINIT).
                    // Empty branch in C.
                } else if resource.n_download_size < CUSTOM_DECAL_MIN_SIZE
                    || resource.n_download_size > CUSTOM_DECAL_MAX_SIZE
                {
                    found_problem = true;
                } else {
                    match decal.init(
                        p_res.p_buffer.as_deref(),
                        resource.n_download_size,
                        playernumber,
                    ) {
                        None => found_problem = true,
                        Some(mut wad) => {
                            if wad.num_items <= 0 {
                                found_problem = true;
                            } else {
                                n_lumps = Some(wad.num_items);
                                p_res.b_translated = true;
                                p_res.n_user_data1 = 0;
                                p_res.n_user_data2 = wad.num_items;

                                if (flags & FCUST_WIPEDATA) != 0 {
                                    // C: free filename, FS_Close, free wad.
                                    wad.close_file();
                                    p_res.p_info = None;
                                } else {
                                    p_res.p_info = Some(wad);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if !found_problem {
        list.prepend(p_res);
        CreateResult { success: true, index: Some(0), n_lumps }
    } else {
        // C frees pBuffer / pInfo / the node here; Rust drops them.
        CreateResult { success: false, index: None, n_lumps }
    }
}

// ---------------------------------------------------------------------------
// SV_CreateCustomizationList / SV_ClearCustomizationList
// ---------------------------------------------------------------------------

/// Warnings emitted by `SV_CreateCustomizationList` (`MsgDev(D_WARN, ...)`),
/// kept as data instead of going straight to the console.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CustomizationListReport {
    pub created: usize,
    pub duplicates: usize,
    pub failed: usize,
    pub warnings: Vec<String>,
}

/// Port of `SV_CreateCustomizationList`. `resources` is the client's
/// resource1 circular list flattened to a slice (same iteration order).
/// Note: C resets `cl->customization.pNext = NULL` first, orphaning any
/// previous nodes; here the list is drained via
/// [`sv_clear_customization_list`] semantics (safe drop/close).
pub fn sv_create_customization_list<S: ResourceSource, D: CustomDecalOps, G: GameHooks>(
    customization: &mut CustomizationList,
    resources: &[Resource],
    source: &S,
    decal: &D,
    game: &G,
) -> CustomizationListReport {
    sv_clear_customization_list(customization);
    let mut report = CustomizationListReport::default();

    for p_res in resources {
        let duplicated = customization
            .entries
            .iter()
            .any(|c| c.resource.rguc_md5_hash == p_res.rguc_md5_hash);
        if duplicated {
            report.warnings
                .push("CreateCustomizationList: duplicate resource detected.".into());
            report.duplicates += 1;
            continue;
        }

        // C: lump_count = 0; SV_CreateCustomization(..., -1, 3, ...)
        // 3 = FCUST_FROMHPAK | FCUST_WIPEDATA
        let result = sv_create_customization(
            customization,
            p_res,
            -1,
            FCUST_FROMHPAK | FCUST_WIPEDATA,
            source,
            decal,
        );
        if !result.success {
            report.warnings
                .push("CreateCustomizationList: ignoring custom decal.".into());
            report.failed += 1;
            continue;
        }

        let idx = result.index.expect("success implies an index");
        // C overwrites unconditionally with lump_count (0 unless the decal
        // path set it), even though creation already stored num_items.
        customization.entries[idx].n_user_data2 = result.n_lumps.unwrap_or(0);
        game.player_customization(&customization.entries[idx]);
        report.created += 1;
    }
    report
}

/// Port of `SV_ClearCustomizationList` (minus the trailing NULL-deref UB;
/// see module docs). The head sentinel itself is the list, so clearing
/// simply drains it.
pub fn sv_clear_customization_list(list: &mut CustomizationList) {
    if list.is_empty() {
        return;
    }
    let taken: Vec<Customization> = std::mem::take(&mut list.entries);
    for mut cur in taken {
        if cur.b_in_use && cur.p_buffer.is_some() {
            cur.p_buffer = None; // Mem_Free(pBuffer)
        }
        if cur.b_in_use {
            if let Some(wad) = &mut cur.p_info {
                if cur.resource.type_ == ResourceType::Decal {
                    wad.close_file(); // free filename + FS_Close
                }
            }
            cur.p_info = None; // Mem_Free(pInfo)
        }
    }
}

// ---------------------------------------------------------------------------
// Consistency list
// ---------------------------------------------------------------------------

/// Port of `SV_FileInConsistencyList`: linear scan until the NULL-name
/// terminator, case-insensitive (`Q_stricmp`) name compare. Returns the
/// matching index (`*out` in C).
pub fn sv_file_in_consistency_list(
    consistency_files: &[ConsistencyEntry],
    resource: &Resource,
) -> Option<usize> {
    for (i, entry) in consistency_files.iter().enumerate() {
        let name = entry.name.as_ref()?; // NULL name = end of list
        if name.eq_ignore_ascii_case(&resource.sz_file_name) {
            return Some(i);
        }
    }
    None
}

/// Error path of `SV_TransferConsistencyInfo`. C calls `Host_Error`
/// (fatal, no return) when studio bounds cannot be obtained; the Rust
/// port surfaces it as an `Err` so the caller decides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConsistencyError {
    HostError(String),
}

impl std::fmt::Display for ConsistencyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConsistencyError::HostError(m) => write!(f, "Host_Error: {m}"),
        }
    }
}
impl std::error::Error for ConsistencyError {}

fn copy_vec3(dst: &mut [u8; 32], offset: usize, v: [f32; 3]) {
    for (k, comp) in v.iter().enumerate() {
        dst[offset + k * 4..offset + k * 4 + 4].copy_from_slice(&comp.to_le_bytes());
    }
}

/// Port of `SV_TransferConsistencyInfo`: for every resource not already
/// flagged, look it up in the consistency list, flag it, MD5 the on-disk
/// file (`sound/` prefix for sounds), and for models embed the
/// force-state/bounds into `rguc_reserved`. Returns the number checked.
/// On bounds failure, resources processed so far keep their mutations
/// (flag + hash), exactly as the C loop would leave them before exiting.
pub fn sv_transfer_consistency_info<O: ConsistencyOps>(
    resources: &mut [Resource],
    consistency_files: &[ConsistencyEntry],
    ops: &O,
) -> Result<i32, ConsistencyError> {
    let mut total: i32 = 0;

    for res in resources.iter_mut() {
        if (res.uc_flags & RES_CHECK_CONSISTENCY) != 0 {
            continue; // already checked?
        }
        let Some(idx) = sv_file_in_consistency_list(consistency_files, res) else {
            continue;
        };
        let check = &consistency_files[idx];

        res.uc_flags |= RES_CHECK_CONSISTENCY;

        let filepath = if res.type_ == ResourceType::Sound {
            format!("sound/{}", res.sz_file_name)
        } else {
            res.sz_file_name.clone()
        };

        res.rguc_md5_hash = ops.hash_file(&filepath);

        if res.type_ == ResourceType::Model {
            match check.force_state {
                ForceType::ModelSpecifyBoundsIfAvail | ForceType::ExactFile => {
                    // only MD5 hash compare
                }
                ForceType::ModelSameBounds => {
                    let (mins, maxs) = ops.studio_bounds(&filepath).ok_or_else(|| {
                        ConsistencyError::HostError(format!(
                            "Mod_GetStudioBounds: couldn't get bounds for {filepath}\n"
                        ))
                    })?;
                    res.rguc_reserved[0x00] = check.force_state as u8;
                    copy_vec3(&mut res.rguc_reserved, 0x01, mins);
                    copy_vec3(&mut res.rguc_reserved, 0x0D, maxs);
                }
                ForceType::ModelSpecifyBounds => {
                    res.rguc_reserved[0x00] = check.force_state as u8;
                    copy_vec3(&mut res.rguc_reserved, 0x01, check.mins);
                    copy_vec3(&mut res.rguc_reserved, 0x0D, check.maxs);
                }
            }
        }
        total += 1;
    }
    Ok(total)
}

// ---------------------------------------------------------------------------
// Wire encoding: SV_SendConsistencyList / SV_SendResources
// ---------------------------------------------------------------------------

/// Port of `SV_SendConsistencyList`. C gates on `mp_consistency->integer`,
/// `sv.num_consistency_resources > 0` and `!svs.currentPlayer->hltv_proxy`;
/// those three caller-state inputs are explicit parameters here.
pub fn sv_send_consistency_list<W: BitWriter>(
    msg: &mut W,
    resources: &[Resource],
    mp_consistency: bool,
    num_consistency_resources: i32,
    hltv_proxy: bool,
) {
    if mp_consistency && num_consistency_resources > 0 && !hltv_proxy {
        let mut last_index: i32 = 0;
        msg.write_one_bit(true);
        for (i, res) in resources.iter().enumerate() {
            if (res.uc_flags & RES_CHECK_CONSISTENCY) == 0 {
                continue;
            }
            let i = i as i32;
            msg.write_one_bit(true);
            msg.write_sbit_long(i - last_index, MAX_MODEL_BITS);
            last_index = i;
        }
    }
    // write end of the list
    msg.write_one_bit(false);
}

/// Port of `SV_SendResources`: writes the `svc_customization` message
/// (spawncount, resource count, per-resource fields with optional MD5
/// and reserved blocks) followed by the consistency list tail.
pub fn sv_send_resources<W: BitWriter>(
    msg: &mut W,
    spawncount: i32,
    resources: &[Resource],
    mp_consistency: bool,
    num_consistency_resources: i32,
    hltv_proxy: bool,
) {
    msg.write_byte(SVC_CUSTOMIZATION);
    msg.write_long(spawncount);
    // g-cont. This is more than HL limit but unmatched with GoldSrc protocol
    msg.write_sbit_long(resources.len() as i32, MAX_MODEL_BITS);

    for res in resources {
        msg.write_sbit_long(res.type_ as i32, 4);
        msg.write_string(&res.sz_file_name);
        msg.write_sbit_long(res.n_index, MAX_MODEL_BITS);
        msg.write_sbit_long(res.n_download_size, 24); // prevent download of very big files?
        msg.write_sbit_long(res.uc_flags as i32, 3); // g-cont. why only first three flags?

        if (res.uc_flags & RES_CUSTOM) != 0 {
            msg.write_bits(&res.rguc_md5_hash);
        }

        if res.rguc_reserved != [0u8; 32] {
            msg.write_one_bit(true);
            msg.write_bits(&res.rguc_reserved);
        } else {
            msg.write_one_bit(false);
        }
    }

    sv_send_consistency_list(
        msg,
        resources,
        mp_consistency,
        num_consistency_resources,
        hltv_proxy,
    );
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MockSource {
        files: HashMap<String, Vec<u8>>,
        hpak: Option<Vec<u8>>,
        load_calls: RefCell<Vec<String>>,
        hpak_calls: RefCell<Vec<String>>,
    }
    impl MockSource {
        fn with_file(name: &str, data: &[u8]) -> Self {
            let mut s = MockSource::default();
            s.files.insert(name.to_string(), data.to_vec());
            s
        }
    }
    impl ResourceSource for MockSource {
        fn load_file(&self, name: &str) -> Option<Vec<u8>> {
            self.load_calls.borrow_mut().push(name.to_string());
            self.files.get(name).cloned()
        }
        fn hpak_get_data_pointer(&self, hpak: &str, _r: &Resource) -> Option<Vec<u8>> {
            self.hpak_calls.borrow_mut().push(hpak.to_string());
            self.hpak.clone()
        }
    }

    #[derive(Clone)]
    struct MockDecal {
        valid: bool,
        wad: Option<CacheWad>,
        init_calls: RefCell<usize>,
    }
    impl MockDecal {
        fn ok(wad: CacheWad) -> Self {
            MockDecal { valid: true, wad: Some(wad), init_calls: RefCell::new(0) }
        }
    }
    impl CustomDecalOps for MockDecal {
        fn validate(&self, data: Option<&[u8]>, _size: i32) -> bool {
            self.valid && data.is_some()
        }
        fn init(&self, _d: Option<&[u8]>, _s: i32, _p: i32) -> Option<CacheWad> {
            *self.init_calls.borrow_mut() += 1;
            self.wad.clone()
        }
    }

    #[derive(Default)]
    struct MockGame {
        calls: RefCell<Vec<(bool, i32)>>, // (b_translated, n_user_data2)
    }
    impl GameHooks for MockGame {
        fn player_customization(&self, c: &Customization) {
            self.calls.borrow_mut().push((c.b_translated, c.n_user_data2));
        }
    }

    #[derive(Default)]
    struct MockOps {
        hash: [u8; 16],
        bounds: Option<([f32; 3], [f32; 3])>,
        hashed: RefCell<Vec<String>>,
        bounds_paths: RefCell<Vec<String>>,
    }
    impl ConsistencyOps for MockOps {
        fn hash_file(&self, path: &str) -> [u8; 16] {
            self.hashed.borrow_mut().push(path.to_string());
            self.hash
        }
        fn studio_bounds(&self, path: &str) -> Option<([f32; 3], [f32; 3])> {
            self.bounds_paths.borrow_mut().push(path.to_string());
            self.bounds
        }
    }

    #[derive(Default)]
    struct RecordingWriter {
        ops: Vec<String>,
    }
    impl RecordingWriter {
        fn joined(&self) -> String {
            self.ops.join("|")
        }
    }
    impl BitWriter for RecordingWriter {
        fn write_one_bit(&mut self, bit: bool) {
            self.ops.push(format!("bit:{bit}"));
        }
        fn write_byte(&mut self, v: u8) {
            self.ops.push(format!("byte:{v}"));
        }
        fn write_long(&mut self, v: i32) {
            self.ops.push(format!("long:{v}"));
        }
        fn write_sbit_long(&mut self, v: i32, bits: u32) {
            self.ops.push(format!("sbit:{v}/{bits}"));
        }
        fn write_string(&mut self, s: &str) {
            self.ops.push(format!("str:{s}"));
        }
        fn write_bits(&mut self, data: &[u8]) {
            let hex: String = data.iter().map(|b| format!("{b:02x}")).collect();
            self.ops.push(format!("bits:{}:{hex}", data.len()));
        }
    }

    fn res(name: &str, ty: ResourceType, size: i32) -> Resource {
        let mut r = Resource::new(name, ty);
        r.n_download_size = size;
        r
    }
    fn custom_decal(name: &str, size: i32) -> Resource {
        let mut r = res(name, ResourceType::Decal, size);
        r.uc_flags = RES_CUSTOM;
        r.rguc_md5_hash = [7; 16];
        r
    }

    #[test]
    fn constants_match_c() {
        assert_eq!(SVC_CUSTOMIZATION, 45);
        assert_eq!(MAX_MODEL_BITS, 11);
        assert_eq!(RES_CHECK_CONSISTENCY, 1 << 7);
        assert_eq!(ResourceType::Decal as i32, 3);
        assert_eq!(ForceType::ModelSpecifyBounds as u8, 2);
        assert_eq!(FCUST_FROMHPAK | FCUST_WIPEDATA, 3);
    }

    #[test]
    fn create_plain_resource_loads_and_prepends() {
        let src = MockSource::with_file("models/a.mdl", b"data");
        let mut list = CustomizationList::new();
        let r = res("models/a.mdl", ResourceType::Model, 4);
        let out = sv_create_customization(&mut list, &r, 0, 0, &src, &CStubCustomDecalOps);
        assert!(out.success);
        assert_eq!(out.index, Some(0));
        assert_eq!(out.n_lumps, None);
        assert_eq!(list.len(), 1);
        assert!(list.entries[0].b_in_use);
        assert_eq!(list.entries[0].p_buffer.as_deref(), Some(b"data".as_slice()));
        assert_eq!(src.load_calls.borrow().len(), 1);
    }

    #[test]
    fn create_missing_file_still_succeeds_for_plain_resource() {
        // C never null-checks FS_LoadFile on this path.
        let src = MockSource::default();
        let mut list = CustomizationList::new();
        let r = res("models/missing.mdl", ResourceType::Model, 10);
        let out = sv_create_customization(&mut list, &r, 0, 0, &src, &CStubCustomDecalOps);
        assert!(out.success);
        assert_eq!(list.entries[0].p_buffer, None);
    }

    #[test]
    fn create_zero_size_fails() {
        let src = MockSource::default();
        let mut list = CustomizationList::new();
        let r = res("models/a.mdl", ResourceType::Model, 0);
        let out = sv_create_customization(&mut list, &r, 0, 0, &src, &CStubCustomDecalOps);
        assert!(!out.success);
        assert!(list.is_empty());
        assert!(src.load_calls.borrow().is_empty());
    }

    #[test]
    fn hpak_hit_skips_filesystem_and_decal_checks() {
        let mut src = MockSource::default();
        src.hpak = Some(b"hpakdata".to_vec());
        let mut list = CustomizationList::new();
        // Custom decal, but HPAK branch must skip validate/init entirely.
        let r = custom_decal("tempdecal.wad", 2048);
        let out = sv_create_customization(&mut list, &r, 2, FCUST_FROMHPAK, &src, &CStubCustomDecalOps);
        assert!(out.success);
        assert_eq!(list.entries[0].p_buffer.as_deref(), Some(b"hpakdata".as_slice()));
        assert!(!list.entries[0].b_translated);
        assert!(list.entries[0].p_info.is_none());
        assert!(src.load_calls.borrow().is_empty());
        assert_eq!(src.hpak_calls.borrow().as_slice(), ["custom.hpk"]);
    }

    #[test]
    fn hpak_miss_fails_even_if_file_exists() {
        let src = MockSource::with_file("tempdecal.wad", b"x");
        let mut list = CustomizationList::new();
        let r = custom_decal("tempdecal.wad", 2048);
        let out = sv_create_customization(&mut list, &r, 2, FCUST_FROMHPAK, &src, &CStubCustomDecalOps);
        assert!(!out.success);
        assert!(list.is_empty());
    }

    #[test]
    fn custom_decal_with_c_stub_validation_fails() {
        let src = MockSource::with_file("tempdecal.wad", b"wad");
        let mut list = CustomizationList::new();
        let r = custom_decal("tempdecal.wad", 2048);
        let out = sv_create_customization(&mut list, &r, 0, 0, &src, &CStubCustomDecalOps);
        assert!(!out.success);
        assert!(list.is_empty());
    }

    #[test]
    fn custom_decal_success_with_and_without_wipedata() {
        let wad = CacheWad::new("tempdecal.wad", 3);
        let decal = MockDecal::ok(wad);
        let src = MockSource::with_file("tempdecal.wad", b"1234");

        let mut list = CustomizationList::new();
        let r = custom_decal("tempdecal.wad", 2048);
        let out = sv_create_customization(&mut list, &r, 5, 0, &src, &decal);
        assert!(out.success);
        assert_eq!(out.n_lumps, Some(3));
        let c = &list.entries[0];
        assert!(c.b_translated);
        assert_eq!(c.n_user_data1, 0);
        assert_eq!(c.n_user_data2, 3);
        assert_eq!(c.resource.playernum, 5);
        assert_eq!(c.p_info.as_ref().unwrap().num_items, 3);

        // FCUST_WIPEDATA: info dropped, translation/userdata kept.
        let mut list2 = CustomizationList::new();
        let out2 = sv_create_customization(&mut list2, &r, 5, FCUST_WIPEDATA, &src, &decal);
        assert!(out2.success);
        assert!(list2.entries[0].p_info.is_none());
        assert!(list2.entries[0].b_translated);
        assert_eq!(list2.entries[0].n_user_data2, 3);
    }

    #[test]
    fn custom_decal_size_window_checked_before_init() {
        let decal = MockDecal::ok(CacheWad::new("w.wad", 1));
        let src = MockSource::with_file("tempdecal.wad", b"1234");
        for size in [100, CUSTOM_DECAL_MAX_SIZE + 1] {
            let mut list = CustomizationList::new();
            let r = custom_decal("tempdecal.wad", size);
            let out = sv_create_customization(&mut list, &r, 0, 0, &src, &decal);
            assert!(!out.success, "size {size}");
        }
        assert_eq!(*decal.init_calls.borrow(), 0);
        // Boundaries are inclusive in C.
        for size in [CUSTOM_DECAL_MIN_SIZE, CUSTOM_DECAL_MAX_SIZE] {
            let mut list = CustomizationList::new();
            let r = custom_decal("tempdecal.wad", size);
            assert!(sv_create_customization(&mut list, &r, 0, 0, &src, &decal).success);
        }
    }

    #[test]
    fn custom_decal_zero_items_fails() {
        let decal = MockDecal::ok(CacheWad::new("w.wad", 0));
        let src = MockSource::with_file("tempdecal.wad", b"1234");
        let mut list = CustomizationList::new();
        let r = custom_decal("tempdecal.wad", 2048);
        assert!(!sv_create_customization(&mut list, &r, 0, 0, &src, &decal).success);
    }

    #[test]
    fn res_custom_flag_bug_aliases_ignoreinit() {
        // flags & RES_CUSTOM (4) == FCUST_IGNOREINIT: validated, then skipped.
        assert_eq!(RES_CUSTOM as u32, FCUST_IGNOREINIT);
        let decal = MockDecal::ok(CacheWad::new("w.wad", 2));
        let src = MockSource::with_file("tempdecal.wad", b"1234");
        let mut list = CustomizationList::new();
        let r = custom_decal("tempdecal.wad", 2048);
        let out = sv_create_customization(&mut list, &r, 0, FCUST_IGNOREINIT, &src, &decal);
        assert!(out.success);
        assert!(!list.entries[0].b_translated);
        assert!(list.entries[0].p_info.is_none());
        assert_eq!(*decal.init_calls.borrow(), 0);
    }

    #[test]
    fn list_creation_dedupes_and_calls_game_hook() {
        let mut src = MockSource::default();
        src.hpak = Some(b"hpak".to_vec());
        let game = MockGame::default();

        let mut a = res("a.mdl", ResourceType::Model, 10);
        a.rguc_md5_hash = [1; 16];
        let mut dup = res("copy.mdl", ResourceType::Model, 10);
        dup.rguc_md5_hash = [1; 16];
        let mut bad = res("bad.mdl", ResourceType::Model, 0);
        bad.rguc_md5_hash = [2; 16];

        let mut list = CustomizationList::new();
        let rep = sv_create_customization_list(&mut list, &[a, dup, bad], &src, &CStubCustomDecalOps, &game);
        assert_eq!(rep.created, 1);
        assert_eq!(rep.duplicates, 1);
        assert_eq!(rep.failed, 1);
        assert_eq!(rep.warnings.len(), 2);
        assert_eq!(game.calls.borrow().len(), 1);
        // flags=3 in C => FROMHPAK path was used for `a` only;
        // `bad` (size 0) is rejected before any HPAK lookup.
        assert_eq!(src.hpak_calls.borrow().len(), 1);
        // playernumber -1 was passed only on the decal path; plain path untouched.
    }

    #[test]
    fn list_creation_decal_playernum_wraps() {
        // flags=3 includes FROMHPAK, so the decal path is skipped; verify
        // the wrap on the direct API instead (documented C cast to u8).
        let decal = MockDecal::ok(CacheWad::new("w.wad", 1));
        let src = MockSource::with_file("tempdecal.wad", b"1234");
        let mut list = CustomizationList::new();
        let r = custom_decal("tempdecal.wad", 2048);
        assert!(sv_create_customization(&mut list, &r, -1, 0, &src, &decal).success);
        assert_eq!(list.entries[0].resource.playernum, 255);
    }

    #[test]
    fn clear_list_drains_safely() {
        let decal = MockDecal::ok(CacheWad::new("w.wad", 1));
        let src = MockSource::with_file("tempdecal.wad", b"1234");
        let mut list = CustomizationList::new();
        let r = custom_decal("tempdecal.wad", 2048);
        assert!(sv_create_customization(&mut list, &r, 0, 0, &src, &decal).success);
        assert_eq!(list.len(), 1);
        sv_clear_customization_list(&mut list); // C crashes here (NULL deref)
        assert!(list.is_empty());
        sv_clear_customization_list(&mut list); // empty: no-op
    }

    #[test]
    fn cachewad_close_file_clears_state() {
        let mut w = CacheWad::new("x.wad", 2);
        w.close_file();
        assert!(w.filename.is_empty());
        assert!(w.file.is_none());
    }

    #[test]
    fn consistency_lookup_case_insensitive_and_terminator() {
        let entries = vec![
            ConsistencyEntry::new("Models/A.mdl", ForceType::ExactFile),
            ConsistencyEntry::terminator(),
            ConsistencyEntry::new("b.mdl", ForceType::ExactFile),
        ];
        let r = res("models/a.MDL", ResourceType::Model, 1);
        assert_eq!(sv_file_in_consistency_list(&entries, &r), Some(0));
        let r2 = res("b.mdl", ResourceType::Model, 1);
        assert_eq!(sv_file_in_consistency_list(&entries, &r2), None); // after terminator
        assert_eq!(sv_file_in_consistency_list(&[], &r), None);
    }

    fn f32_bytes(v: [f32; 3]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    #[test]
    fn transfer_specifybounds_and_sound_prefix() {
        let ops = MockOps { hash: [9; 16], ..Default::default() };
        let mut entries = vec![
            ConsistencyEntry::new("a.mdl", ForceType::ModelSpecifyBounds),
            ConsistencyEntry::new("s.wav", ForceType::ExactFile),
            ConsistencyEntry::terminator(),
        ];
        entries[0].mins = [1.0, 2.0, 3.0];
        entries[0].maxs = [4.0, 5.0, 6.0];

        let mut resources = vec![
            res("a.mdl", ResourceType::Model, 1),
            res("s.wav", ResourceType::Sound, 1),
            res("other.mdl", ResourceType::Model, 1),
        ];
        let total = sv_transfer_consistency_info(&mut resources, &entries, &ops).unwrap();
        assert_eq!(total, 2);
        assert_eq!(ops.hashed.borrow().as_slice(), ["a.mdl", "sound/s.wav"]);

        let m = &resources[0];
        assert_eq!(m.uc_flags & RES_CHECK_CONSISTENCY, RES_CHECK_CONSISTENCY);
        assert_eq!(m.rguc_md5_hash, [9; 16]);
        assert_eq!(m.rguc_reserved[0], ForceType::ModelSpecifyBounds as u8);
        assert_eq!(&m.rguc_reserved[1..13], f32_bytes([1.0, 2.0, 3.0]).as_slice());
        assert_eq!(&m.rguc_reserved[13..25], f32_bytes([4.0, 5.0, 6.0]).as_slice());
        assert_eq!(&m.rguc_reserved[25..], &[0u8; 7]);

        // ExactFile sound: hash set, reserved untouched.
        assert_eq!(resources[1].rguc_reserved, [0; 32]);
        // Unmatched resource untouched.
        assert_eq!(resources[2].uc_flags & RES_CHECK_CONSISTENCY, 0);
    }

    #[test]
    fn transfer_skips_already_checked() {
        let ops = MockOps::default();
        let entries = vec![
            ConsistencyEntry::new("a.mdl", ForceType::ExactFile),
            ConsistencyEntry::terminator(),
        ];
        let mut r = res("a.mdl", ResourceType::Model, 1);
        r.uc_flags = RES_CHECK_CONSISTENCY;
        let total = sv_transfer_consistency_info(&mut [r], &entries, &ops).unwrap();
        assert_eq!(total, 0);
        assert!(ops.hashed.borrow().is_empty());
    }

    #[test]
    fn transfer_samebounds_uses_studio_bounds() {
        let ops = MockOps {
            bounds: Some(([-1.0; 3], [1.0; 3])),
            ..Default::default()
        };
        let entries = vec![
            ConsistencyEntry::new("a.mdl", ForceType::ModelSameBounds),
            ConsistencyEntry::terminator(),
        ];
        let mut resources = vec![res("a.mdl", ResourceType::Model, 1)];
        assert_eq!(sv_transfer_consistency_info(&mut resources, &entries, &ops).unwrap(), 1);
        assert_eq!(resources[0].rguc_reserved[0], ForceType::ModelSameBounds as u8);
        assert_eq!(&resources[0].rguc_reserved[1..13], f32_bytes([-1.0; 3]).as_slice());
        assert_eq!(ops.bounds_paths.borrow().as_slice(), ["a.mdl"]);
    }

    #[test]
    fn transfer_samebounds_failure_is_host_error_after_mutation() {
        let ops = MockOps { hash: [3; 16], bounds: None, ..Default::default() };
        let entries = vec![
            ConsistencyEntry::new("a.mdl", ForceType::ModelSameBounds),
            ConsistencyEntry::terminator(),
        ];
        let mut resources = vec![res("a.mdl", ResourceType::Model, 1)];
        let err = sv_transfer_consistency_info(&mut resources, &entries, &ops).unwrap_err();
        assert!(matches!(err, ConsistencyError::HostError(_)));
        // Flag + hash were already written before Host_Error in C.
        assert_ne!(resources[0].uc_flags & RES_CHECK_CONSISTENCY, 0);
        assert_eq!(resources[0].rguc_md5_hash, [3; 16]);
    }

    #[test]
    fn transfer_if_avail_does_not_fetch_bounds() {
        let ops = MockOps::default(); // bounds: None would error if consulted
        let entries = vec![
            ConsistencyEntry::new("a.mdl", ForceType::ModelSpecifyBoundsIfAvail),
            ConsistencyEntry::terminator(),
        ];
        let mut resources = vec![res("a.mdl", ResourceType::Model, 1)];
        assert_eq!(sv_transfer_consistency_info(&mut resources, &entries, &ops).unwrap(), 1);
        assert!(ops.bounds_paths.borrow().is_empty());
        assert_eq!(resources[0].rguc_reserved, [0; 32]);
    }

    #[test]
    fn send_consistency_list_delta_encoding() {
        let mut resources: Vec<Resource> = (0..4).map(|i| res(&format!("f{i}"), ResourceType::Model, 1)).collect();
        resources[1].uc_flags = RES_CHECK_CONSISTENCY;
        resources[3].uc_flags = RES_CHECK_CONSISTENCY;

        let mut w = RecordingWriter::default();
        sv_send_consistency_list(&mut w, &resources, true, 2, false);
        assert_eq!(w.joined(), "bit:true|bit:true|sbit:1/11|bit:true|sbit:2/11|bit:false");

        // Disabled (any gate off): only the terminator bit.
        let mut w = RecordingWriter::default();
        sv_send_consistency_list(&mut w, &resources, false, 2, false);
        assert_eq!(w.joined(), "bit:false");
        let mut w = RecordingWriter::default();
        sv_send_consistency_list(&mut w, &resources, true, 0, false);
        assert_eq!(w.joined(), "bit:false");
        let mut w = RecordingWriter::default();
        sv_send_consistency_list(&mut w, &resources, true, 2, true);
        assert_eq!(w.joined(), "bit:false");
    }

    #[test]
    fn send_resources_full_sequence() {
        let mut a = res("a.mdl", ResourceType::Model, 100);
        a.n_index = 7;
        a.rguc_md5_hash = [0xAB; 16]; // not RES_CUSTOM: MD5 must be omitted
        let mut b = res("b.wav", ResourceType::Sound, 200);
        b.n_index = 3;
        b.uc_flags = RES_CUSTOM;
        b.rguc_md5_hash = [0xCD; 16];
        b.rguc_reserved[0] = 2; // non-zero reserved: block present

        let mut w = RecordingWriter::default();
        sv_send_resources(&mut w, 42, &[a, b], false, 0, false);

        let md5_hex = "cd".repeat(16);
        let mut reserved_hex = String::from("02");
        reserved_hex.push_str(&"00".repeat(31));
        let expected = format!(
            "byte:45|long:42|sbit:2/11|sbit:2/4|str:a.mdl|sbit:7/11|sbit:100/24|sbit:0/3|bit:false|sbit:0/4|str:b.wav|sbit:3/11|sbit:200/24|sbit:4/3|bits:16:{md5_hex}|bit:true|bits:32:{reserved_hex}|bit:false"
        );
        assert_eq!(w.joined(), expected);
    }

    #[test]
    fn md5_rfc1321_vectors() {
        let hex = |d: &[u8; 16]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(hex(&md5_bytes(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(&md5_bytes(b"abc")), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            hex(&md5_bytes(b"The quick brown fox jumps over the lazy dog")),
            "9e107d9d372bb6826bd81d3542a419d6"
        );
        // 56-byte boundary: padding spills into a second block.
        assert_eq!(
            hex(&md5_bytes(&[b'a'; 56])),
            "3b0c8ac703f828b04c6c197006d17218"
        );
        assert_eq!(
            hex(&md5_bytes(&[b'a'; 1_000_000])),
            "7707d6ae4e027c70eea2a935c2296f21"
        );
    }

    #[test]
    fn vec_bit_writer_matches_net_buffer_semantics() {
        let mut w = VecBitWriter::new();
        w.write_byte(45);
        assert_eq!(w.bytes(), [45]);
        assert_eq!(w.bits_written(), 8);

        let mut w = VecBitWriter::new();
        w.write_one_bit(true);
        w.write_one_bit(false);
        w.write_one_bit(true);
        assert_eq!(w.bytes(), [0b101]);

        // BF_WriteLong == BF_WriteSBitLong(v, 32): 31 payload bits + sign.
        let mut w = VecBitWriter::new();
        w.write_long(42);
        assert_eq!(w.bytes(), [42, 0, 0, 0]);
        let mut w = VecBitWriter::new();
        w.write_long(-1);
        assert_eq!(w.bytes(), [255, 255, 255, 255]);

        // SBitLong(-2, 4): low 3 bits of 0x80000000-2 = 0b110, sign bit 1.
        let mut w = VecBitWriter::new();
        w.write_sbit_long(-2, 4);
        assert_eq!(w.bytes(), [0b1110]);
        assert_eq!(w.bits_written(), 4);

        // String bytes (incl. NUL) round-trip as raw bytes.
        let mut w = VecBitWriter::new();
        w.write_string("A");
        assert_eq!(w.bytes(), [b'A', 0]);

        let mut w = VecBitWriter::new();
        w.write_bits(&[0xAB, 0xCD]);
        assert_eq!(w.into_bytes(), vec![0xAB, 0xCD]);

        // Integration: first byte of svc_customization stream is 45.
        let mut w = VecBitWriter::new();
        sv_send_resources(&mut w, 0, &[], false, 0, false);
        assert_eq!(w.bytes()[0], SVC_CUSTOMIZATION);
        assert!(!w.is_empty());
    }

    #[test]
    fn neutral_trait_defaults_do_not_panic() {
        struct EmptySource;
        impl ResourceSource for EmptySource {}
        struct EmptyOps;
        impl ConsistencyOps for EmptyOps {}
        struct EmptyWriter;
        impl BitWriter for EmptyWriter {}

        let src = EmptySource;
        assert_eq!(src.load_file("x.mdl"), None);
        assert_eq!(src.hpak_get_data_pointer("custom.hpk", &res("x", ResourceType::Model, 1)), None);
        let ops = EmptyOps;
        assert_eq!(ops.hash_file("x.mdl"), [0; 16]);
        assert_eq!(ops.studio_bounds("x.mdl"), None);

        let r = res("models/a.mdl", ResourceType::Model, 10);
        let mut writer = EmptyWriter;
        writer.write_one_bit(true);
        writer.write_byte(45);
        writer.write_long(1);
        writer.write_sbit_long(-1, 11);
        writer.write_string("s");
        writer.write_bits(&[1, 2]);
        sv_send_resources(&mut writer, 1, &[r.clone()], false, 0, false);

        NoopGameHooks.player_customization(&Customization::new(r.clone()));

        // Plain resource with a load miss still succeeds (C semantics).
        let mut list = CustomizationList::new();
        let out = sv_create_customization(&mut list, &r, 0, 0, &src, &CStubCustomDecalOps);
        assert!(out.success);
        assert_eq!(list.entries[0].p_buffer, None);
    }

    #[test]
    fn fs_backed_source_hash_and_hpak() {
        use std::path::PathBuf;
        let dir = std::env::temp_dir().join(format!("w2-b066-fs-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::create_dir_all(dir.join("sound")).unwrap();
        std::fs::write(dir.join("models/a.mdl"), b"abc").unwrap();
        std::fs::write(dir.join("sound/s.wav"), b"abc").unwrap();

        // Build a minimal 1-lump HPAK (64-bit dir entry, 152 bytes).
        let lump: &[u8] = b"hpak-lump-data";
        let hash = md5_bytes(lump);
        let mut pak: Vec<u8> = Vec::new();
        pak.extend_from_slice(&IDCUSTOM_HEADER.to_le_bytes());
        pak.extend_from_slice(&IDCUSTOM_VERSION.to_le_bytes());
        pak.extend_from_slice(&0i32.to_le_bytes()); // seek, patched below
        let lump_seek = pak.len() as i32;
        pak.extend_from_slice(lump);
        let dir_off = pak.len() as i32;
        pak.extend_from_slice(&1i32.to_le_bytes()); // num_lumps
        let mut entry = vec![0u8; HPAK_DIR_ENTRY_SIZE_64];
        entry[HPAK_DIR_MD5_OFFSET..HPAK_DIR_MD5_OFFSET + 16].copy_from_slice(&hash);
        entry[144..148].copy_from_slice(&lump_seek.to_le_bytes());
        entry[148..152].copy_from_slice(&(lump.len() as i32).to_le_bytes());
        pak.extend_from_slice(&entry);
        pak[8..12].copy_from_slice(&dir_off.to_le_bytes());
        std::fs::write(dir.join("custom.hpk"), &pak).unwrap();

        let src = FsResourceSource::new(dir.clone());
        assert_eq!(src.load_file("models/a.mdl"), Some(b"abc".to_vec()));
        assert_eq!(src.load_file("models/missing.mdl"), None);

        let mut wanted = res("whatever.wad", ResourceType::Decal, lump.len() as i32);
        wanted.rguc_md5_hash = hash;
        assert_eq!(src.hpak_get_data_pointer("custom.hpk", &wanted), Some(lump.to_vec()));
        // Extension-less name gets ".hpk" appended, like C.
        assert_eq!(src.hpak_get_data_pointer("custom", &wanted), Some(lump.to_vec()));
        let mut other = wanted.clone();
        other.rguc_md5_hash = [1; 16];
        assert_eq!(src.hpak_get_data_pointer("custom.hpk", &other), None);
        assert_eq!(src.hpak_get_data_pointer("nope.hpk", &wanted), None);
        assert_eq!(hpak_data_for_hash(&pak[..8], &hash), None); // truncated

        // End-to-end: HPAK hit creates the customization.
        let mut list = CustomizationList::new();
        let out = sv_create_customization(&mut list, &wanted, 0, FCUST_FROMHPAK, &src, &CStubCustomDecalOps);
        assert!(out.success);
        assert_eq!(list.entries[0].p_buffer.as_deref(), Some(lump));

        // FS-backed consistency hashing, incl. the sound/ prefix path.
        let ops = FsConsistencyOps::new(dir.clone());
        let abc_hash: [u8; 16] = [
            0x90, 0x01, 0x50, 0x98, 0x3c, 0xd2, 0x4f, 0xb0,
            0xd6, 0x96, 0x3f, 0x7d, 0x28, 0xe1, 0x7f, 0x72,
        ];
        assert_eq!(ops.hash_file("sound/s.wav"), abc_hash);
        assert_eq!(ops.hash_file("missing.bin"), [0; 16]);
        assert_eq!(ops.studio_bounds("models/a.mdl"), None); // neutral default

        let entries = vec![
            ConsistencyEntry::new("s.wav", ForceType::ExactFile),
            ConsistencyEntry::terminator(),
        ];
        let mut resources = vec![res("s.wav", ResourceType::Sound, 3)];
        assert_eq!(sv_transfer_consistency_info(&mut resources, &entries, &ops).unwrap(), 1);
        assert_eq!(resources[0].rguc_md5_hash, abc_hash);

        let _: PathBuf = dir.clone();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
