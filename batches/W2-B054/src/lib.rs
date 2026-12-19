//! PASS 1 port of `xash3d/engine/common/model.c` (3361 lines, Xash3D FWGS).
//!
//! REAL (byte-exact, little-endian file format):
//! - `dheader_t`/`dheader31_t`/`dextrahdr_t` and every lump record from
//!   `xash3d/common/bspfile.h` parsed from raw bytes (`*_SIZE` consts match
//!   the C `sizeof`), BlueShift lump swap + HL-alpha (mapversion 220) rules.
//! - `Mod_LoadBrushModel` order: entities, planes, vertexes, edges,
//!   surfedges, textures (mip headers + `+`/`-` anim sequencing), lighting
//!   (Q1 white expand / HL RGB), visibility, texinfo (mipadjust), faces
//!   (name-derived SURF flags, bounds+extents), marksurfaces, leafs
//!   (underwater flag mutation), nodes (parenting), clipnodes / clipnodes31,
//!   submodels (mins/maxs spread by 1px), hull0-from-nodes, per-submodel
//!   flags / origin-brush entity scan.
//! - Pure tree accessors: `Mod_PointInLeaf`, `Mod_PointLeafnum`,
//!   `mod_leaf_point_contents`, `Mod_BoxLeafnums`, `Mod_BoxVisible`,
//!   `Mod_AmbientLevels`, `Mod_CompressVis`/`Mod_DecompressVis`,
//!   `Mod_LeafPVS`/`Mod_LeafPHS`, `Mod_CalcPHS`, `Mod_SetupHulls`,
//!   `Mod_ArrayUsage`/`Mod_GlobUsage` classification, `Mod_PrintBSPFileSizes`
//!   accounting, header dispatch in `Mod_LoadModel` (studio/sprite/alias/
//!   brush by magic), `Mod_FindName`/`Mod_RegisterModel`/`Mod_Handle`
//!   registry semantics, studio cache (`Mod_Calloc`/`Mod_LoadCacheFile`).
//!
//! Hooks / realization (see SUMMARY.md REALIZATION): FS and GL texture
//! upload go through the local `ByteSource` / `TextureLoader` traits.
//! `decode_miptex_rgba` + `upload_miptex_rgba` are real CPU/GL-subset bodies
//! behind [`GlTextureBackend`] (neutral defaults, [`RecordingTextureGl`] for
//! tests, [`RealGlTextures`] concrete FFI in the W3-B003 style; the legacy
//! `gl_upload_texture(name, raw)` delegates to the real backend and requires
//! a current GL context, like C `GL_LoadTexture`). Surface mesh building is
//! real: `surface_polygon_verts` / `build_polygon_mesh` /
//! `subdivide_polygon` / `build_surface_polygons` / `tessellate_polygon`
//! port `Mod_BuildPolygon`/`Mod_SubdividePolygon`/`Mod_BuildSurfacePolygons`/
//! `Mod_TesselatePolygon` (fan + centre-fan pieces, tangent space, ST/LM
//! coords); the no-arg `mod_tesselate_polygon()` is kept as a compat shim
//! (the C entry needs surf+model, which the real `tessellate_polygon`
//! takes). HQ/wad/sky/luma/normal material resolution above the mip bytes
//! stays with the integrator's `TextureLoader`. Runtime structs are local
//! minimal types marked `dedup` (the canonical ones live in `com_model.h`).
//!
//! Deviations from fatal `Host_Error` sites: most become `ModError`;
//! non-fatal `Host_MapDesignError` sites (non-fatal unless cvar) become
//! truncations/skips exactly where the C code recovers, otherwise errors.

pub type Vec3 = [f32; 3];

// ---------------------------------------------------------------- constants
// bspfile.h
pub const Q1BSP_VERSION: i32 = 29;
pub const HLBSP_VERSION: i32 = 30;
pub const XTBSP_VERSION: i32 = 31;
pub const IDEXTRAHEADER: u32 = u32::from_le_bytes(*b"XASH");
pub const EXTRA_VERSION: i32 = 2;
pub const DELUXEMAP_VERSION: i32 = 1;
pub const IDDELUXEMAPHEADER: u32 = u32::from_le_bytes(*b"QLIT");
pub const MAX_MAP_HULLS: usize = 4;
pub const SURF_NOCULL: i32 = 1 << 0;
pub const SURF_PLANEBACK: i32 = 1 << 1;
pub const SURF_DRAWSKY: i32 = 1 << 2;
pub const SURF_WATERCSG: i32 = 1 << 3;
pub const SURF_DRAWTURB: i32 = 1 << 4;
pub const SURF_DRAWTILED: i32 = 1 << 5;
pub const SURF_CONVEYOR: i32 = 1 << 6;
pub const SURF_UNDERWATER: i32 = 1 << 7;
pub const SURF_TRANSPARENT: i32 = 1 << 8;
pub const SURF_REFLECT: i32 = 1 << 31;
pub const LM_STYLES: usize = 4;
pub const LS_NORMAL: u8 = 0x00;
pub const LS_UNUSED: u8 = 0xFE;
pub const LS_NONE: u8 = 0xFF;
pub const MAX_MAP_MODELS: usize = 1024;
pub const MAX_MAP_ENTSTRING: usize = 0x80000;
pub const MAX_MAP_PLANES: usize = 65536;
pub const MAX_MAP_NODES: usize = 32767;
pub const MAX_MAP_CLIPNODES: usize = 32767;
pub const MAX_MAP_LEAFS: usize = 32767;
pub const MAX_MAP_VERTS: usize = 65535;
pub const MAX_MAP_FACES: usize = 65535;
pub const MAX_MAP_MARKSURFACES: usize = 65535;
pub const MAX_MAP_TEXINFO: usize = MAX_MAP_FACES;
pub const MAX_MAP_EDGES: usize = 0x100000;
pub const MAX_MAP_SURFEDGES: usize = 0x200000;
pub const MAX_MAP_TEXTURES: usize = 2048;
pub const MAX_MAP_MIPTEX: usize = 0x2000000;
pub const MAX_MAP_LIGHTING: usize = 0x2000000;
pub const MAX_MAP_VISIBILITY: usize = 0x800000;

pub const LUMP_ENTITIES: usize = 0;
pub const LUMP_PLANES: usize = 1;
pub const LUMP_TEXTURES: usize = 2;
pub const LUMP_VERTEXES: usize = 3;
pub const LUMP_VISIBILITY: usize = 4;
pub const LUMP_NODES: usize = 5;
pub const LUMP_TEXINFO: usize = 6;
pub const LUMP_FACES: usize = 7;
pub const LUMP_LIGHTING: usize = 8;
pub const LUMP_CLIPNODES: usize = 9;
pub const LUMP_LEAFS: usize = 10;
pub const LUMP_MARKSURFACES: usize = 11;
pub const LUMP_EDGES: usize = 12;
pub const LUMP_SURFEDGES: usize = 13;
pub const LUMP_MODELS: usize = 14;
pub const HEADER_LUMPS: usize = 15;
pub const LUMP_CLIPNODES2: usize = 15;
pub const LUMP_CLIPNODES3: usize = 16;
pub const HEADER_LUMPS_31: usize = 17;
pub const EXTRA_LUMPS: usize = 8;
pub const TEX_SPECIAL: i32 = 1 << 0;
pub const NUM_AMBIENTS: usize = 4;

// const.h contents
pub const CONTENTS_EMPTY: i32 = -1;
pub const CONTENTS_SOLID: i32 = -2;
pub const CONTENTS_WATER: i32 = -3;
pub const CONTENTS_SLIME: i32 = -4;
pub const CONTENTS_LAVA: i32 = -5;
pub const CONTENTS_SKY: i32 = -6;
pub const CONTENTS_ORIGIN: i32 = -7;
pub const CONTENTS_CLIP: i32 = -8;

// mathlib.h planes
pub const PLANE_X: u8 = 0;
pub const PLANE_Y: u8 = 1;
pub const PLANE_Z: u8 = 2;
pub const PLANE_NONAXIAL: u8 = 3;

// mod_local.h / gl_local.h / protocol.h
pub const MAX_BOX_LEAFS: usize = 256;
pub const DVIS_PVS: usize = 0;
pub const DVIS_PHS: usize = 1;
pub const ANIM_CYCLE: i32 = 2;
pub const MODEL_CONVEYOR: i32 = 1 << 0;
pub const MODEL_HAS_ORIGIN: i32 = 1 << 1;
pub const MODEL_LIQUID: i32 = 1 << 2;
pub const BLOCK_SIZE_DEFAULT: i32 = 128;
pub const BLOCK_SIZE_MAX: i32 = 1024;
pub const MAX_MODELS: usize = 1 << 11;
pub const MAX_SIDE_VERTS: usize = 512;
pub const LM_SAMPLE_SIZE_DEFAULT: i32 = 16;

// magic headers (little-endian u32 of first 4 bytes)
pub const IDSTUDIOHEADER: u32 = ('T' as u32) << 24 | ('S' as u32) << 16 | ('D' as u32) << 8 | 'I' as u32;
pub const IDSPRITEHEADER: u32 = ('P' as u32) << 24 | ('S' as u32) << 16 | ('D' as u32) << 8 | 'I' as u32;
/// Quake alias ("MDL" models) id "IDPO". model.c has no alias case in its
/// switch (falls to "unknown format"); `classify_magic` still recognises it
/// so the orchestrator can route it to the alias loader (other C files).
pub const IDALIASHEADER: u32 = u32::from_le_bytes(*b"IDPO");

// disk record sizes (bspfile.h, packed LE as in file)
pub const DLUMP_SIZE: usize = 8;
pub const DHEADER_SIZE: usize = 4 + HEADER_LUMPS * DLUMP_SIZE; // 124
pub const DHEADER31_SIZE: usize = 4 + HEADER_LUMPS_31 * DLUMP_SIZE; // 140
pub const DEXTRAHDR_SIZE: usize = 8 + EXTRA_LUMPS * DLUMP_SIZE; // 72
pub const DMODEL_SIZE: usize = 64;
pub const DVERTEX_SIZE: usize = 12;
pub const DPLANE_SIZE: usize = 20;
pub const DNODE_SIZE: usize = 24;
pub const DLEAF_SIZE: usize = 28;
pub const DCLIPNODE_SIZE: usize = 8;
pub const DTEXINFO_SIZE: usize = 40;
pub const DEDGE_SIZE: usize = 4;
pub const DSURFEDGE_SIZE: usize = 4;
pub const DMARKFACE_SIZE: usize = 2;
pub const DFACE_SIZE: usize = 20;
pub const MIP_T_SIZE: usize = 16 + 4 + 4 + 16; // 40
/// `sizeof(msurface_t)`-adjacent accounting from Mod_PrintBSPFileSizes uses
/// the C runtime struct sizes; kept as named consts for the size report.
pub const RUNTIME_SIZES: [(&str, usize); 10] = [
    ("dmodel", DMODEL_SIZE),
    ("dplane", DPLANE_SIZE),
    ("dvertex", DVERTEX_SIZE),
    ("dnode", DNODE_SIZE),
    ("dtexinfo", DTEXINFO_SIZE),
    ("dface", DFACE_SIZE),
    ("dclipnode", DCLIPNODE_SIZE),
    ("dleaf", DLEAF_SIZE),
    ("dmarkface", DMARKFACE_SIZE),
    ("dsurfedge", DSURFEDGE_SIZE),
];

pub const CM_HULLMINS: [Vec3; MAX_MAP_HULLS] = [
    [-16.0, -16.0, -36.0],
    [-16.0, -16.0, -18.0],
    [0.0, 0.0, 0.0],
    [-32.0, -32.0, -32.0],
];
pub const CM_HULLMAXS: [Vec3; MAX_MAP_HULLS] = [
    [16.0, 16.0, 36.0],
    [16.0, 16.0, 18.0],
    [0.0, 0.0, 0.0],
    [32.0, 32.0, 32.0],
];

// ---------------------------------------------------------------- errors
#[derive(Debug, Clone, PartialEq)]
pub enum ModError {
    Truncated { what: &'static str, need: usize, have: usize },
    FunnyLumpSize { lump: &'static str, filelen: usize, record: usize },
    BadVersion { found: i32, expected: i32 },
    SampleSizeMismatch { model: i32, world: i32 },
    NoSubmodels,
    NoNodes,
    NoLeafs,
    NoPlanes,
    BadMiptex { index: i32, numtextures: usize },
    BadPlaneIndex { index: i32, count: usize },
    BadTexinfoIndex { index: i32 },
    BadNodeChild { child: i16 },
    BadLeafIndex { index: i32, count: usize },
    BadNodeIndex { index: i32, count: usize },
    BadMarkSurface { index: i32, count: usize },
    BadVisOfs { ofs: i32, len: usize },
    BadEdge { index: i32 },
    Leaf0NotSolid,
    TreeCycle,
    MalformedEntities(&'static str),
    UnknownFormat { magic: u32 },
    ExternalLoader { kind: ModType },
    FileNotFound(String),
    TooManyModels,
    BadHandle(i32),
}

impl std::fmt::Display for ModError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self)
    }
}
impl std::error::Error for ModError {}
pub type ModResult<T> = Result<T, ModError>;

// ---------------------------------------------------------------- LE reads
fn rd_i32(b: &[u8], off: usize, what: &'static str) -> ModResult<i32> {
    let s = b.get(off..off + 4).ok_or(ModError::Truncated { what, need: off + 4, have: b.len() })?;
    Ok(i32::from_le_bytes(s.try_into().unwrap()))
}
fn rd_u32(b: &[u8], off: usize, what: &'static str) -> ModResult<u32> {
    let s = b.get(off..off + 4).ok_or(ModError::Truncated { what, need: off + 4, have: b.len() })?;
    Ok(u32::from_le_bytes(s.try_into().unwrap()))
}
fn rd_i16(b: &[u8], off: usize, what: &'static str) -> ModResult<i16> {
    let s = b.get(off..off + 2).ok_or(ModError::Truncated { what, need: off + 2, have: b.len() })?;
    Ok(i16::from_le_bytes(s.try_into().unwrap()))
}
fn rd_u16(b: &[u8], off: usize, what: &'static str) -> ModResult<u16> {
    let s = b.get(off..off + 2).ok_or(ModError::Truncated { what, need: off + 2, have: b.len() })?;
    Ok(u16::from_le_bytes(s.try_into().unwrap()))
}
fn rd_f32(b: &[u8], off: usize, what: &'static str) -> ModResult<f32> {
    Ok(f32::from_le_bytes(rd_i32(b, off, what)?.to_le_bytes()))
}
fn rd_vec3(b: &[u8], off: usize, what: &'static str) -> ModResult<Vec3> {
    Ok([rd_f32(b, off, what)?, rd_f32(b, off + 4, what)?, rd_f32(b, off + 8, what)?])
}
fn check_lump_len(filelen: usize, record: usize, lump: &'static str) -> ModResult<usize> {
    if record == 0 || filelen % record != 0 {
        return Err(ModError::FunnyLumpSize { lump, filelen, record });
    }
    Ok(filelen / record)
}

// ---------------------------------------------------------------- disk structs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dlump { pub fileofs: i32, pub filelen: i32 }
impl Dlump {
    pub fn parse(b: &[u8], off: usize) -> ModResult<Self> {
        Ok(Self { fileofs: rd_i32(b, off, "dlump.fileofs")?, filelen: rd_i32(b, off + 4, "dlump.filelen")? })
    }
    pub fn slice<'a>(&self, buf: &'a [u8], what: &'static str) -> ModResult<&'a [u8]> {
        let (ofs, len) = (self.fileofs as usize, self.filelen as usize);
        buf.get(ofs..ofs.checked_add(len).ok_or(ModError::Truncated { what, need: ofs + len, have: buf.len() })?)
            .ok_or(ModError::Truncated { what, need: ofs + len, have: buf.len() })
    }
    pub fn is_empty(&self) -> bool { self.filelen <= 0 }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DHeader { pub version: i32, pub lumps: Vec<Dlump> }
pub fn parse_dheader(b: &[u8]) -> ModResult<DHeader> {
    let version = rd_i32(b, 0, "dheader.version")?;
    let n = if version == XTBSP_VERSION { HEADER_LUMPS_31 } else { HEADER_LUMPS };
    let mut lumps = Vec::with_capacity(n);
    for i in 0..n { lumps.push(Dlump::parse(b, 4 + i * DLUMP_SIZE)?); }
    Ok(DHeader { version, lumps })
}
/// Version-31 header (17 lumps), byte-exact.
pub fn parse_dheader31(b: &[u8]) -> ModResult<DHeader> {
    let version = rd_i32(b, 0, "dheader31.version")?;
    let mut lumps = Vec::with_capacity(HEADER_LUMPS_31);
    for i in 0..HEADER_LUMPS_31 { lumps.push(Dlump::parse(b, 4 + i * DLUMP_SIZE)?); }
    Ok(DHeader { version, lumps })
}
#[derive(Debug, Clone, PartialEq)]
pub struct DExtraHdr { pub id: u32, pub version: i32, pub lumps: Vec<Dlump> }
pub fn parse_dextrahdr(b: &[u8]) -> ModResult<DExtraHdr> {
    let id = rd_u32(b, 0, "dextrahdr.id")?;
    let version = rd_i32(b, 4, "dextrahdr.version")?;
    let mut lumps = Vec::with_capacity(EXTRA_LUMPS);
    for i in 0..EXTRA_LUMPS { lumps.push(Dlump::parse(b, 8 + i * DLUMP_SIZE)?); }
    Ok(DExtraHdr { id, version, lumps })
}

#[derive(Debug, Clone, PartialEq)]
pub struct DModelDisk { pub mins: Vec3, pub maxs: Vec3, pub origin: Vec3, pub headnode: [i32; MAX_MAP_HULLS], pub visleafs: i32, pub firstface: i32, pub numfaces: i32 }
pub fn parse_dmodel(b: &[u8], off: usize) -> ModResult<DModelDisk> {
    Ok(DModelDisk {
        mins: rd_vec3(b, off, "dmodel.mins")?,
        maxs: rd_vec3(b, off + 12, "dmodel.maxs")?,
        origin: rd_vec3(b, off + 24, "dmodel.origin")?,
        headnode: [rd_i32(b, off + 36, "dmodel.headnode")?, rd_i32(b, off + 40, "dmodel.headnode")?, rd_i32(b, off + 44, "dmodel.headnode")?, rd_i32(b, off + 48, "dmodel.headnode")?],
        visleafs: rd_i32(b, off + 52, "dmodel.visleafs")?,
        firstface: rd_i32(b, off + 56, "dmodel.firstface")?,
        numfaces: rd_i32(b, off + 60, "dmodel.numfaces")?,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DPlaneDisk { pub normal: Vec3, pub dist: f32, pub typ: i32 }
pub fn parse_dplane(b: &[u8], off: usize) -> ModResult<DPlaneDisk> {
    Ok(DPlaneDisk { normal: rd_vec3(b, off, "dplane.normal")?, dist: rd_f32(b, off + 12, "dplane.dist")?, typ: rd_i32(b, off + 16, "dplane.type")? })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DNodeDisk { pub planenum: i32, pub children: [i16; 2], pub mins: [i16; 3], pub maxs: [i16; 3], pub firstface: u16, pub numfaces: u16 }
pub fn parse_dnode(b: &[u8], off: usize) -> ModResult<DNodeDisk> {
    Ok(DNodeDisk {
        planenum: rd_i32(b, off, "dnode.planenum")?,
        children: [rd_i16(b, off + 4, "dnode.children")?, rd_i16(b, off + 6, "dnode.children")?],
        mins: [rd_i16(b, off + 8, "dnode.mins")?, rd_i16(b, off + 10, "dnode.mins")?, rd_i16(b, off + 12, "dnode.mins")?],
        maxs: [rd_i16(b, off + 14, "dnode.maxs")?, rd_i16(b, off + 16, "dnode.maxs")?, rd_i16(b, off + 18, "dnode.maxs")?],
        firstface: rd_u16(b, off + 20, "dnode.firstface")?,
        numfaces: rd_u16(b, off + 22, "dnode.numfaces")?,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DLeafDisk { pub contents: i32, pub visofs: i32, pub mins: [i16; 3], pub maxs: [i16; 3], pub firstmarksurface: u16, pub nummarksurfaces: u16, pub ambient_level: [u8; NUM_AMBIENTS] }
pub fn parse_dleaf(b: &[u8], off: usize) -> ModResult<DLeafDisk> {
    let mut amb = [0u8; NUM_AMBIENTS];
    for i in 0..NUM_AMBIENTS { amb[i] = *b.get(off + 24 + i).ok_or(ModError::Truncated { what: "dleaf.ambient", need: off + 28, have: b.len() })?; }
    Ok(DLeafDisk {
        contents: rd_i32(b, off, "dleaf.contents")?,
        visofs: rd_i32(b, off + 4, "dleaf.visofs")?,
        mins: [rd_i16(b, off + 8, "dleaf.mins")?, rd_i16(b, off + 10, "dleaf.mins")?, rd_i16(b, off + 12, "dleaf.mins")?],
        maxs: [rd_i16(b, off + 14, "dleaf.maxs")?, rd_i16(b, off + 16, "dleaf.maxs")?, rd_i16(b, off + 18, "dleaf.maxs")?],
        firstmarksurface: rd_u16(b, off + 20, "dleaf.firstmarksurface")?,
        nummarksurfaces: rd_u16(b, off + 22, "dleaf.nummarksurfaces")?,
        ambient_level: amb,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DClipNodeDisk { pub planenum: i32, pub children: [i16; 2] }
pub fn parse_dclipnode(b: &[u8], off: usize) -> ModResult<DClipNodeDisk> {
    Ok(DClipNodeDisk { planenum: rd_i32(b, off, "dclipnode.planenum")?, children: [rd_i16(b, off + 4, "dclipnode.children")?, rd_i16(b, off + 6, "dclipnode.children")?] })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DTexInfoDisk { pub vecs: [[f32; 4]; 2], pub miptex: i32, pub flags: i32 }
pub fn parse_dtexinfo(b: &[u8], off: usize) -> ModResult<DTexInfoDisk> {
    let mut vecs = [[0f32; 4]; 2];
    for j in 0..2 { for k in 0..4 { vecs[j][k] = rd_f32(b, off + (j * 4 + k) * 4, "dtexinfo.vecs")?; } }
    Ok(DTexInfoDisk { vecs, miptex: rd_i32(b, off + 32, "dtexinfo.miptex")?, flags: rd_i32(b, off + 36, "dtexinfo.flags")? })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DFaceDisk { pub planenum: u16, pub side: i16, pub firstedge: i32, pub numedges: i16, pub texinfo: i16, pub styles: [u8; LM_STYLES], pub lightofs: i32 }
pub fn parse_dface(b: &[u8], off: usize) -> ModResult<DFaceDisk> {
    let mut styles = [0u8; LM_STYLES];
    for i in 0..LM_STYLES { styles[i] = *b.get(off + 12 + i).ok_or(ModError::Truncated { what: "dface.styles", need: off + 16, have: b.len() })?; }
    Ok(DFaceDisk {
        planenum: rd_u16(b, off, "dface.planenum")?,
        side: rd_i16(b, off + 2, "dface.side")?,
        firstedge: rd_i32(b, off + 4, "dface.firstedge")?,
        numedges: rd_i16(b, off + 8, "dface.numedges")?,
        texinfo: rd_i16(b, off + 10, "dface.texinfo")?,
        styles,
        lightofs: rd_i32(b, off + 16, "dface.lightofs")?,
    })
}

/// `mip_t` (wadfile.h): name[16], width, height, offsets[4].
#[derive(Debug, Clone, PartialEq)]
pub struct MipTex { pub name: [u8; 16], pub width: u32, pub height: u32, pub offsets: [u32; 4] }
impl MipTex {
    pub fn parse(b: &[u8], off: usize) -> ModResult<Self> {
        let mut name = [0u8; 16];
        let s = b.get(off..off + 16).ok_or(ModError::Truncated { what: "mip_t.name", need: off + 16, have: b.len() })?;
        name.copy_from_slice(s);
        let mut offsets = [0u32; 4];
        for i in 0..4 { offsets[i] = rd_u32(b, off + 24 + i * 4, "mip_t.offsets")?; }
        Ok(Self { name, width: rd_u32(b, off + 16, "mip_t.width")?, height: rd_u32(b, off + 20, "mip_t.height")?, offsets })
    }
    pub fn name_str(&self) -> String {
        let end = self.name.iter().position(|&c| c == 0).unwrap_or(16);
        String::from_utf8_lossy(&self.name[..end]).into_owned()
    }
    /// Size formula used by Mod_LoadTextures for the internal fallback path.
    pub fn internal_size(&self, bmodel_version: i32) -> usize {
        let mut size = MIP_T_SIZE + ((self.width as usize * self.height as usize * 85) >> 6);
        if bmodel_version >= HLBSP_VERSION { size += 2 + 768; }
        size
    }
}

// ---------------------------------------------------------------- FS / GL hooks (dedup traits)
/// Byte source replacing `FS_LoadFile` (registry, deluxemap, studio cache).
pub trait ByteSource {
    fn load(&self, path: &str) -> ModResult<Vec<u8>>;
    fn exists(&self, path: &str) -> bool { let _ = path; false }
}
/// In-memory source, handy for tests / PASS 1 wiring.
#[derive(Debug, Default, Clone)]
pub struct MemSource { pub files: Vec<(String, Vec<u8>)> }
impl ByteSource for MemSource {
    fn load(&self, path: &str) -> ModResult<Vec<u8>> {
        self.files.iter().find(|(n, _)| n == path).map(|(_, b)| b.clone()).ok_or_else(|| ModError::FileNotFound(path.to_string()))
    }
    fn exists(&self, path: &str) -> bool { self.files.iter().any(|(n, _)| n == path) }
}

/// Texture upload hook replacing `GL_LoadTexture` in `Mod_LoadTextures`.
/// Returns a GL texture number (0 = `tr.defaultTexture` fallback in C when
/// the loader reports 0; here 0 is kept verbatim, caller owns the mapping).
pub trait TextureLoader {
    fn load_mip(&self, _name: &str, _width: u32, _height: u32, _offsets: [u32; 4], _raw: &[u8]) -> u32 { 0 }
    fn free_texture(&self, _texnum: u32) {}
}
#[derive(Debug, Default, Clone, Copy)]
pub struct NoTextureLoader;
impl TextureLoader for NoTextureLoader {}

/// Decode a raw miptex slice (bytes starting at the `mip_t` header, exactly
/// what `load_brush_model` hands to `TextureLoader::load_mip`) into RGBA8.
/// Level-0 pixels are 8-bit indices at `offsets[0]` (C imagelib
/// `Image_LoadMIP`): a HL custom palette (`u16` 256 + 768 bytes right after
/// the 4 mips, `((w*h*85)>>6)` bytes in) is used verbatim when present and
/// sane; without one (Q1 miptex) indices expand to grayscale — the Q1/HL
/// palette tables live in imagelib, outside this crate. Names starting
/// with `{` are transparent: palette index 255 gets alpha 0 (C
/// `LUMP_TRANSPARENT` handling). Returns `None` on any malformed input
/// (short header, zero size, offsets/pixels outside `raw`); never panics.
pub fn decode_miptex_rgba(name: &str, raw: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mt = MipTex::parse(raw, 0).ok()?;
    let (w, h) = (mt.width, mt.height);
    if w == 0 || h == 0 { return None; }
    let pixels = (w as usize).checked_mul(h as usize)?;
    if pixels > MAX_MAP_MIPTEX { return None; }
    let ofs0 = mt.offsets[0] as usize;
    if ofs0 == 0 { return None; }
    let src = raw.get(ofs0..ofs0.checked_add(pixels)?)?;
    // HL custom palette, if the slice actually carries one (mirrors the
    // imagelib size check: header + all mips + short + 768 bytes).
    let pal_at = ofs0.checked_add((pixels * 85) >> 6)?;
    let palette: Option<&[u8]> = raw.get(pal_at + 2..pal_at + 2 + 768)
        .filter(|_| raw.get(pal_at..pal_at + 2).map(|c| u16::from_le_bytes([c[0], c[1]])) == Some(256));
    let transparent = name.starts_with('{');
    let mut out = Vec::with_capacity(pixels.checked_mul(4)?);
    for &idx in src {
        let (r, g, b) = match palette {
            Some(p) => (p[idx as usize * 3], p[idx as usize * 3 + 1], p[idx as usize * 3 + 2]),
            None => (idx, idx, idx),
        };
        let a = if transparent && idx == 255 { 0 } else { 255 };
        out.extend_from_slice(&[r, g, b, a]);
    }
    Some((w, h, out))
}

// GL constants for the concrete FFI subset below (core GL 1.x values).
pub const GL_TEXTURE_2D: u32 = 0x0DE1;
pub const GL_RGBA: u32 = 0x1908;
pub const GL_UNSIGNED_BYTE: u32 = 0x1401;
pub const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
pub const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
pub const GL_TEXTURE_WRAP_S: u32 = 0x2802;
pub const GL_TEXTURE_WRAP_T: u32 = 0x2803;
pub const GL_LINEAR: i32 = 0x2601;
pub const GL_REPEAT: i32 = 0x2901;

/// Texture-upload backend, W3-B003 style: methods mirror the `pgl*` calls a
/// GL upload needs. Default bodies are neutral (gen → 0 = "no texture",
/// void methods no-op), so headless integrators lose nothing; the real
/// backend is [`RealGlTextures`], tests use [`RecordingTextureGl`].
pub trait GlTextureBackend {
    fn gen_texture(&mut self) -> u32 { 0 }
    fn bind_texture(&mut self, _target: u32, _tex: u32) {}
    fn tex_parameteri(&mut self, _target: u32, _pname: u32, _param: i32) {}
    fn tex_image_2d_rgba(&mut self, _target: u32, _level: i32, _width: u32, _height: u32, _pixels: &[u8]) {}
    fn delete_texture(&mut self, _tex: u32) {}
}

/// Neutral backend: every call is the trait default (`gen_texture` → 0).
#[derive(Debug, Default, Clone, Copy)]
pub struct NullTextureGl;
impl GlTextureBackend for NullTextureGl {}

/// One recorded GL call (for tests / diagnostics).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GlTextureCommand {
    Gen(u32),
    Bind(u32, u32),
    Parameteri(u32, u32, i32),
    TexImage2d { target: u32, level: i32, width: u32, height: u32, pixels: usize },
    Delete(u32),
}
/// Recording backend: real upload orchestration lands as real command
/// records; generated ids start at 1 and increase monotonically.
#[derive(Debug, Default)]
pub struct RecordingTextureGl {
    pub commands: Vec<GlTextureCommand>,
    next: u32,
}
impl RecordingTextureGl {
    pub fn new() -> Self { Self { commands: Vec::new(), next: 1 } }
    pub fn count_images(&self) -> usize {
        self.commands.iter().filter(|c| matches!(c, GlTextureCommand::TexImage2d { .. })).count()
    }
}
impl GlTextureBackend for RecordingTextureGl {
    fn gen_texture(&mut self) -> u32 {
        let id = self.next;
        self.next = self.next.saturating_add(1).max(1);
        self.commands.push(GlTextureCommand::Gen(id));
        id
    }
    fn bind_texture(&mut self, target: u32, tex: u32) { self.commands.push(GlTextureCommand::Bind(target, tex)); }
    fn tex_parameteri(&mut self, target: u32, pname: u32, param: i32) { self.commands.push(GlTextureCommand::Parameteri(target, pname, param)); }
    fn tex_image_2d_rgba(&mut self, target: u32, level: i32, width: u32, height: u32, pixels: &[u8]) {
        self.commands.push(GlTextureCommand::TexImage2d { target, level, width, height, pixels: pixels.len() });
    }
    fn delete_texture(&mut self, tex: u32) { self.commands.push(GlTextureCommand::Delete(tex)); }
}

/// `TextureLoader` adapter over any [`GlTextureBackend`] (state behind a
/// `RefCell`, since the trait takes `&self`). Speculative re-entry during
/// an upload yields 0 instead of panicking.
#[derive(Debug, Default)]
pub struct BackendTextureLoader<B: GlTextureBackend> {
    pub backend: std::cell::RefCell<B>,
}
impl<B: GlTextureBackend> BackendTextureLoader<B> {
    pub fn new(backend: B) -> Self { Self { backend: std::cell::RefCell::new(backend) } }
}
impl<B: GlTextureBackend> TextureLoader for BackendTextureLoader<B> {
    fn load_mip(&self, name: &str, _width: u32, _height: u32, _offsets: [u32; 4], raw: &[u8]) -> u32 {
        match self.backend.try_borrow_mut() {
            Ok(mut b) => upload_miptex_rgba(name, raw, &mut *b),
            Err(_) => 0,
        }
    }
    fn free_texture(&self, texnum: u32) {
        if let Ok(mut b) = self.backend.try_borrow_mut() { b.delete_texture(texnum); }
    }
}

/// Real upload orchestration (the `Mod_LoadTextures` internal-mip path,
/// minus HQ/wad/sky resolution which stays in the caller's loader): decode
/// miptex → RGBA, gen/bind a texture, LINEAR + REPEAT params, upload level
/// 0. Returns the backend texture id, or 0 when the mip is undecodable or
/// the backend refuses to allocate an id (C `tr.defaultTexture` fallback
/// is the caller's mapping of that 0).
pub fn upload_miptex_rgba(name: &str, raw: &[u8], backend: &mut dyn GlTextureBackend) -> u32 {
    let Some((w, h, rgba)) = decode_miptex_rgba(name, raw) else { return 0 };
    let tex = backend.gen_texture();
    if tex == 0 { return 0; }
    backend.bind_texture(GL_TEXTURE_2D, tex);
    backend.tex_parameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    backend.tex_parameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    backend.tex_parameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
    backend.tex_parameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
    backend.tex_image_2d_rgba(GL_TEXTURE_2D, 0, w, h, &rgba);
    tex
}

// ---- real OpenGL FFI subset (platform realization, W3-B003 style) ----
// Hand-declared core GL 1.x entry points, linked against system libGL.
// The crate creates no context: calls go to the current context owned by
// the integrator (glX/EGL/SDL), exactly like C `GL_LoadTexture`.
#[link(name = "GL")]
extern "C" {
    fn glGenTextures(n: i32, textures: *mut u32);
    fn glBindTexture(target: u32, texture: u32);
    fn glTexParameteri(target: u32, pname: u32, param: i32);
    fn glTexImage2D(target: u32, level: i32, internal_format: i32, width: i32, height: i32, border: i32, format: u32, ty: u32, pixels: *const std::ffi::c_void);
    fn glDeleteTextures(n: i32, textures: *const u32);
    fn glGetError() -> u32;
}

/// Concrete GL backend: every method is a direct FFI call into the current
/// GL context. Constructing it performs no GL calls (safe headless);
/// calling upload methods requires a current context, like the C code.
#[derive(Debug, Default, Clone, Copy)]
pub struct RealGlTextures;
impl RealGlTextures {
    pub fn new() -> Self { Self }
    /// `glGetError()` of the current context (0 = GL_NO_ERROR).
    pub fn get_error(&self) -> u32 { unsafe { glGetError() } }
}
impl GlTextureBackend for RealGlTextures {
    fn gen_texture(&mut self) -> u32 {
        let mut tex = 0u32;
        unsafe { glGenTextures(1, &mut tex) };
        tex
    }
    fn bind_texture(&mut self, target: u32, tex: u32) { unsafe { glBindTexture(target, tex) } }
    fn tex_parameteri(&mut self, target: u32, pname: u32, param: i32) { unsafe { glTexParameteri(target, pname, param) } }
    fn tex_image_2d_rgba(&mut self, target: u32, level: i32, width: u32, height: u32, pixels: &[u8]) {
        let ptr = if pixels.is_empty() { std::ptr::null() } else { pixels.as_ptr() };
        unsafe {
            glTexImage2D(target, level, GL_RGBA as i32, width as i32, height as i32, 0, GL_RGBA, GL_UNSIGNED_BYTE, ptr.cast());
        }
    }
    fn delete_texture(&mut self, tex: u32) {
        if tex != 0 { unsafe { glDeleteTextures(1, &tex) } }
    }
}

/// Legacy free-function upload (signature preserved from PASS 1): decodes
/// the miptex in `raw` and uploads it through [`RealGlTextures`]. Like C
/// `GL_LoadTexture` it needs a current GL context; headless callers should
/// use [`upload_miptex_rgba`] with [`NullTextureGl`]/[`RecordingTextureGl`]
/// or go through the [`TextureLoader`] trait. Returns 0 on bad input.
pub fn gl_upload_texture(name: &str, raw: &[u8]) -> u32 {
    upload_miptex_rgba(name, raw, &mut RealGlTextures::new())
}

// ---------------------------------------------------------------- runtime types (dedup: canonical in com_model.h)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MPlane { pub normal: Vec3, pub dist: f32, pub typ: u8, pub signbits: u8 }
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MVertex { pub position: Vec3 }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MEdge { pub v: [u16; 2], pub cached_edge_offset: u32 }
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color24 { pub r: u8, pub g: u8, pub b: u8 }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TreeRef { Node(usize), Leaf(usize) }

#[derive(Debug, Clone, PartialEq)]
pub struct MNode {
    pub contents: i32,
    pub visframe: i32,
    pub minmaxs: [f32; 6],
    pub parent: Option<usize>,
    pub plane: usize,
    pub children: [TreeRef; 2],
    pub firstsurface: u16,
    pub numsurfaces: u16,
}
#[derive(Debug, Clone, PartialEq)]
pub struct MLeaf {
    pub contents: i32,
    pub visframe: i32,
    pub minmaxs: [f32; 6],
    pub parent: Option<usize>,
    /// Offset into `BrushModel::visdata` (`compressed_vis`), None if visofs=-1.
    pub compressed_vis_ofs: Option<usize>,
    /// Offset into `BrushModel::pas_data` (set by `calc_phs`).
    pub compressed_pas_ofs: Option<usize>,
    /// Index into `BrushModel::marksurfaces`.
    pub firstmarksurface: usize,
    pub nummarksurfaces: i32,
    pub ambient_sound_level: [u8; NUM_AMBIENTS],
}
#[derive(Debug, Clone, PartialEq)]
pub struct MTexInfo { pub vecs: [[f32; 4]; 2], pub mipadjust: f32, pub texture: usize, pub flags: i32 }
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MSurface {
    pub visframe: i32,
    pub plane: usize,
    pub flags: i32,
    pub firstedge: i32,
    pub numedges: i32,
    pub texturemins: [i16; 2],
    pub extents: [i16; 2],
    pub texinfo: usize,
    pub styles: [u8; LM_STYLES],
    /// Index into `lightdata` (Color24 units), None if lightofs=-1 / no lightdata.
    pub light_sample_ofs: Option<usize>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct TextureInfo {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub gl_texturenum: u32,
    pub fb_texturenum: u32,
    pub nm_texturenum: u32,
    pub anim_total: i32,
    pub anim_min: i32,
    pub anim_max: i32,
    pub anim_next: Option<usize>,
    pub alternate_anims: Option<usize>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct SubModel {
    pub mins: Vec3,
    pub maxs: Vec3,
    pub origin: Vec3,
    pub headnode: [i32; MAX_MAP_HULLS],
    pub visleafs: i32,
    pub firstface: i32,
    pub numfaces: i32,
}
/// Per-submodel view computed by the tail loop of Mod_LoadBrushModel.
#[derive(Debug, Clone, PartialEq)]
pub struct SubModelView {
    pub mins: Vec3,
    pub maxs: Vec3,
    pub origin: Vec3,
    pub headnode: [i32; MAX_MAP_HULLS],
    pub firstmodelsurface: i32,
    pub nummodelsurfaces: i32,
    pub radius: f32,
    pub numleafs: i32,
    pub flags: i32,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Hull {
    pub clipnodes: Vec<DClipNodeDisk>,
    pub firstclipnode: i32,
    pub lastclipnode: i32,
    pub clip_mins: Vec3,
    pub clip_maxs: Vec3,
}
impl Default for Hull {
    fn default() -> Self { Self { clipnodes: Vec::new(), firstclipnode: 0, lastclipnode: 0, clip_mins: [0.0; 3], clip_maxs: [0.0; 3] } }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorldInfo {
    pub version: i32,
    pub mapversion: i32,
    pub lm_sample_size: i32,
    pub block_size: i32,
    pub texdatasize: usize,
    pub litdatasize: usize,
    pub vecdatasize: usize,
    pub entdatasize: usize,
    pub visdatasize: usize,
    pub has_mirrors: bool,
    pub sky_sphere: bool,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub size: Vec3,
    pub message: String,
    pub hull_sizes: [Vec3; MAX_MAP_HULLS],
}

#[derive(Debug, Clone, PartialEq)]
pub struct BrushModel {
    pub name: String,
    pub version: i32,
    pub world: WorldInfo,
    pub submodels: Vec<SubModel>,
    pub submodel_views: Vec<SubModelView>,
    pub planes: Vec<MPlane>,
    pub leafs: Vec<MLeaf>,
    pub vertexes: Vec<MVertex>,
    pub edges: Vec<MEdge>,
    pub nodes: Vec<MNode>,
    pub texinfo: Vec<MTexInfo>,
    pub surfaces: Vec<MSurface>,
    pub surfedges: Vec<i32>,
    /// Resolved surface indices (C stores pointers).
    pub marksurfaces: Vec<u16>,
    pub textures: Vec<TextureInfo>,
    pub visdata: Vec<u8>,
    pub pas_data: Vec<u8>,
    pub lightdata: Vec<Color24>,
    pub deluxedata: Vec<Color24>,
    pub entities: Vec<u8>,
    pub hulls: [Hull; MAX_MAP_HULLS],
    /// C `loadmodel->numclipnodes` (count for <31, sum for 31).
    pub numclipnodes: i32,
    pub numframes: i32,
    /// Effective `model_t.numleafs` after the submodel tail loop (= last
    /// submodel visleafs). `leafs.len()` is the on-disk leaf count.
    pub numleafs: i32,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub radius: f32,
    pub flags: i32,
    pub wadlist: Vec<String>,
    pub max_surfaces: i32,
}
impl BrushModel {
    pub fn numleafs_usize(&self) -> usize { self.numleafs.max(0) as usize }
    pub fn leaf_pvs(&self, leaf: usize) -> Vec<u8> { leaf_pvs(self, leaf) }
    pub fn leaf_phs(&self, leaf: usize) -> Vec<u8> { leaf_phs(self, leaf) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ModType { Bad = -1, Brush = 0, Sprite = 1, Alias = 2, Studio = 3 }
/// Alias: C `modtype_t` (com_model.h); `ModError::ExternalLoader` referred to this as `ModelKind`.
pub type ModelKind = ModType;
impl ModType {
    pub fn from_i32(v: i32) -> Self {
        match v { 0 => ModType::Brush, 1 => ModType::Sprite, 2 => ModType::Alias, 3 => ModType::Studio, _ => ModType::Bad }
    }
}

/// Header-id dispatch of `Mod_LoadModel` (model.c switch on first u32 LE).
/// Versions 28..31 all classify as Brush (28 is remapped inside the loader).
pub fn classify_magic(magic: u32) -> ModType {
    match magic {
        IDSTUDIOHEADER => ModType::Studio,
        IDSPRITEHEADER => ModType::Sprite,
        IDALIASHEADER => ModType::Alias,
        28 | 29 | 30 | 31 => ModType::Brush, // Q1/HL/XT BSP versions (29/30/31)
        _ => ModType::Bad,
    }
}
pub fn magic_of(b: &[u8]) -> ModResult<u32> { rd_u32(b, 0, "model.magic") }

#[derive(Debug, Clone, PartialEq)]
pub enum LoadedModel {
    Brush(Box<BrushModel>),
    /// Studio/sprite/alias loaders live in mod_studio.c / sprite.c (not this
    /// file); PASS 1 records the dispatch + raw length only.
    External { kind: ModType, raw_len: usize },
}
impl LoadedModel {
    pub fn ty(&self) -> ModType {
        match self { LoadedModel::Brush(_) => ModType::Brush, LoadedModel::External { kind, .. } => *kind }
    }
    pub fn numframes(&self) -> i32 {
        match self { LoadedModel::Brush(m) => m.numframes.max(1), LoadedModel::External { .. } => 1 }
    }
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        match self { LoadedModel::Brush(m) => Some((m.mins, m.maxs)), LoadedModel::External { .. } => None }
    }
}

// ---------------------------------------------------------------- load context
#[derive(Debug, Clone, PartialEq)]
pub struct LoadContext {
    pub loading: bool,
    /// GI client hull bounds (gameinfo_s), hulls 1..3 used by clipnode loader.
    pub hull_mins: [Vec3; MAX_MAP_HULLS],
    pub hull_maxs: [Vec3; MAX_MAP_HULLS],
    /// Previous world version / sample size for the "can't mix" check.
    /// `prev_lm_sample_size == 0` disables the check (standalone bmodel).
    pub prev_world_version: i32,
    pub prev_lm_sample_size: i32,
    pub large_lightmaps: bool,
    /// ENGINE_BUILD_SURFMESHES (surface flag side-effect for `!` textures).
    pub build_surfmeshes: bool,
    /// Try loading `<model>.dlit` deluxemap (needs ByteSource in loader fn).
    pub load_deluxe: bool,
}
impl Default for LoadContext {
    fn default() -> Self {
        Self {
            loading: false,
            hull_mins: CM_HULLMINS,
            hull_maxs: CM_HULLMAXS,
            prev_world_version: HLBSP_VERSION,
            prev_lm_sample_size: 0,
            large_lightmaps: false,
            build_surfmeshes: false,
            load_deluxe: false,
        }
    }
}
impl LoadContext {
    pub fn for_world() -> Self { Self { loading: true, ..Default::default() } }
}

// ---------------------------------------------------------------- small math (dedup: mathlib.h)
fn dot3(a: Vec3, b: Vec3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn vec_len3(a: Vec3) -> f32 { dot3(a, a).sqrt() }
fn vec_is_null(a: Vec3) -> bool { a[0] == 0.0 && a[1] == 0.0 && a[2] == 0.0 }
fn vec_average(a: Vec3, b: Vec3) -> Vec3 { [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5] }
/// RadiusFromBounds (mathlib.c): length of per-axis max(|mins|,|maxs|).
pub fn radius_from_bounds(mins: Vec3, maxs: Vec3) -> f32 {
    let mut corner = [0f32; 3];
    for i in 0..3 { corner[i] = mins[i].abs().max(maxs[i].abs()); }
    vec_len3(corner)
}
fn clear_bounds() -> (Vec3, Vec3) { ([9999.0; 3], [-9999.0; 3]) }
fn add_point_to_bounds(p: Vec3, mins: &mut Vec3, maxs: &mut Vec3) {
    for i in 0..3 {
        if p[i] < mins[i] { mins[i] = p[i]; }
        if p[i] > maxs[i] { maxs[i] = p[i]; }
    }
}

/// `PlaneDiff(p, plane)`: axial shortcut for type<3, else dot-normal.
pub fn plane_diff(p: Vec3, plane: &MPlane) -> f32 {
    let d = if plane.typ < 3 { p[plane.typ as usize] } else { dot3(p, plane.normal) };
    d - plane.dist
}

/// `BOX_ON_PLANE_SIDE` (mathlib.h) + `BoxOnPlaneSide` (world.c, dedup'd here).
pub fn box_on_plane_side(emins: Vec3, emaxs: Vec3, p: &MPlane) -> i32 {
    if p.typ < 3 {
        let t = p.typ as usize;
        if p.dist <= emins[t] { return 1; }
        if p.dist >= emaxs[t] { return 2; }
        return 3;
    }
    let (mut d1, mut d2) = (0.0f32, 0.0f32);
    // signbits: bit set when normal[i] < 0 (set at plane load).
    let pick = |i: usize, mins_side: bool, sb: u8| -> f32 {
        if (sb >> i) & 1 == 1 { if mins_side { emins[i] } else { emaxs[i] } } else if mins_side { emaxs[i] } else { emins[i] }
    };
    match p.signbits {
        0 => { d1 = dot3(p.normal, emaxs); d2 = dot3(p.normal, emins); }
        1..=7 => {
            for i in 0..3 { d1 += p.normal[i] * pick(i, true, p.signbits); d2 += p.normal[i] * pick(i, false, p.signbits); }
        }
        _ => {}
    }
    let mut sides = 0;
    if d1 >= p.dist { sides = 1; }
    if d2 < p.dist { sides |= 2; }
    sides
}

// ---------------------------------------------------------------- vis compress
/// `Mod_CompressVis` (row = (numleafs+7)>>3 bytes of `input`).
pub fn compress_vis(input: &[u8], numleafs: usize) -> Vec<u8> {
    let visrow = (numleafs + 7) >> 3;
    let mut out = Vec::new();
    let mut j = 0usize;
    while j < visrow {
        let b = *input.get(j).unwrap_or(&0);
        out.push(b);
        if b != 0 { j += 1; continue; }
        // count run of zeros (C: rep starts 1, capped at 255)
        let mut rep: u8 = 1;
        j += 1;
        while j < visrow {
            if input.get(j).copied().unwrap_or(0) != 0 || rep == 255 { break; }
            rep += 1;
            j += 1;
        }
        out.push(rep);
    }
    out
}

/// `Mod_DecompressVis`: None input = all visible (0xFF row).
pub fn decompress_vis(input: Option<&[u8]>, numleafs: usize) -> Vec<u8> {
    let row = (numleafs + 7) >> 3;
    let Some(input) = input else { return vec![0xFF; row]; };
    let mut out = Vec::with_capacity(row);
    let mut i = 0usize;
    while out.len() < row {
        let c = *input.get(i).unwrap_or(&0);
        if c != 0 {
            out.push(c);
            i += 1;
            continue;
        }
        let rep = *input.get(i + 1).unwrap_or(&0) as usize;
        i += 2;
        for _ in 0..rep {
            if out.len() >= row { break; }
            out.push(0);
        }
        if rep == 0 { break; } // truncated input guard (C reads past end)
    }
    out
}

fn leaf_pvs(model: &BrushModel, leaf: usize) -> Vec<u8> {
    let num = model.numleafs_usize();
    if model.visdata.is_empty() || leaf == 0 || leaf >= model.leafs.len() {
        return decompress_vis(None, num);
    }
    match model.leafs[leaf].compressed_vis_ofs {
        Some(ofs) => decompress_vis(model.visdata.get(ofs..), num),
        None => decompress_vis(None, num),
    }
}
fn leaf_phs(model: &BrushModel, leaf: usize) -> Vec<u8> {
    let num = model.numleafs_usize();
    if model.visdata.is_empty() || leaf == 0 || leaf >= model.leafs.len() {
        return decompress_vis(None, num);
    }
    match model.leafs[leaf].compressed_pas_ofs {
        Some(ofs) => decompress_vis(model.pas_data.get(ofs..), num),
        None => decompress_vis(None, num),
    }
}

// ---------------------------------------------------------------- tree accessors
/// `Mod_PointInLeaf`.
pub fn point_in_leaf(model: &BrushModel, p: Vec3, start: TreeRef) -> ModResult<usize> {
    let mut node = start;
    let cap = model.nodes.len() + model.leafs.len() + 2;
    for _ in 0..cap {
        match node {
            TreeRef::Leaf(i) => return Ok(i),
            TreeRef::Node(ni) => {
                let n = model.nodes.get(ni).ok_or(ModError::BadNodeIndex { index: ni as i32, count: model.nodes.len() })?;
                if n.contents < 0 {
                    // unified C node/leaf: a contents-bearing "node" slot is a leaf
                    return Err(ModError::BadNodeIndex { index: ni as i32, count: model.nodes.len() });
                }
                let plane = &model.planes[n.plane];
                let side = usize::from(plane_diff(p, plane) <= 0.0);
                node = n.children[side];
            }
        }
    }
    Err(ModError::TreeCycle)
}
pub fn mod_leaf_point_contents(model: &BrushModel, p: Vec3) -> ModResult<i32> {
    let leaf = point_in_leaf(model, p, TreeRef::Node(0))?;
    Ok(model.leafs[leaf].contents)
}
/// `Mod_PointLeafnum` (no worldmodel => 0; here: empty nodes => 0).
pub fn point_leafnum(model: Option<&BrushModel>, p: Vec3) -> i32 {
    let Some(m) = model else { return 0 };
    if m.nodes.is_empty() || m.leafs.is_empty() { return 0; }
    match point_in_leaf(m, p, TreeRef::Node(0)) { Ok(i) => i as i32, Err(_) => 0 }
}

/// `Mod_AmbientLevels`: copies the leaf's 4 ambient bytes.
pub fn ambient_levels(model: &BrushModel, p: Vec3) -> [u8; NUM_AMBIENTS] {
    if model.nodes.is_empty() { return [0; NUM_AMBIENTS]; }
    match point_in_leaf(model, p, TreeRef::Node(0)) {
        Ok(i) => model.leafs.get(i).map(|l| l.ambient_sound_level).unwrap_or([0; NUM_AMBIENTS]),
        Err(_) => [0; NUM_AMBIENTS],
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Leaflist { pub list: Vec<i16>, pub topnode: i32, pub overflowed: bool }

/// `Mod_BoxLeafnums` against the loaded tree. Leaf numbers are
/// `leaf_index - 1` (solid leaf 0 => -1), as in C.
pub fn box_leafnums(model: &BrushModel, mins: Vec3, maxs: Vec3, listsize: usize) -> Leaflist {
    let mut ll = Leaflist { list: Vec::new(), topnode: -1, overflowed: false };
    if model.nodes.is_empty() { return ll; }
    // Iterative preorder matching Mod_BoxLeafnums_r visit order.
    let mut stack: Vec<TreeRef> = vec![TreeRef::Node(0)];
    let cap = (model.nodes.len() + model.leafs.len() + 2) * 4;
    let mut steps = 0usize;
    while let Some(cur) = stack.pop() {
        steps += 1;
        if steps > cap { break; }
        match cur {
            TreeRef::Leaf(li) => {
                if ll.list.len() >= listsize { ll.overflowed = true; continue; }
                ll.list.push(li as i16 - 1);
            }
            TreeRef::Node(ni) => {
                let Some(n) = model.nodes.get(ni) else { continue };
                if n.contents == CONTENTS_SOLID { continue; }
                let plane = &model.planes[n.plane];
                let s = box_on_plane_side(mins, maxs, plane);
                if s == 1 {
                    stack.push(n.children[0]);
                } else if s == 2 {
                    stack.push(n.children[1]);
                } else {
                    if ll.topnode == -1 { ll.topnode = ni as i32; }
                    stack.push(n.children[1]);
                    stack.push(n.children[0]);
                }
            }
        }
    }
    ll
}

/// `Mod_BoxVisible`: any boxed leaf (num != -1) visible in `visbits`.
pub fn box_visible(model: &BrushModel, mins: Vec3, maxs: Vec3, visbits: Option<&[u8]>) -> bool {
    let Some(visbits) = visbits else { return true };
    let ll = box_leafnums(model, mins, maxs, MAX_BOX_LEAFS);
    for &leafnum in &ll.list {
        if leafnum != -1 {
            let ln = leafnum as usize;
            if visbits.get(ln >> 3).copied().unwrap_or(0) & (1 << (ln & 7)) != 0 { return true; }
        }
    }
    false
}

// ---------------------------------------------------------------- hulls / usage accounting
pub fn setup_hulls() -> ([Vec3; MAX_MAP_HULLS], [Vec3; MAX_MAP_HULLS]) { (CM_HULLMINS, CM_HULLMAXS) }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsageLevel { Ok, VeryFull, Danger, Overflow }
pub fn usage_level(items: i64, maxitems: i64) -> (f32, UsageLevel) {
    let pct = if maxitems != 0 { items as f32 * 100.0 / maxitems as f32 } else { 0.0 };
    let lvl = if pct > 99.9 { UsageLevel::Overflow } else if pct > 95.0 { UsageLevel::Danger } else if pct > 80.0 { UsageLevel::VeryFull } else { UsageLevel::Ok };
    (pct, lvl)
}
/// `Mod_ArrayUsage` return value (bytes used).
pub fn array_usage(items: i64, maxitems: i64, itemsize: i64) -> i64 {
    let _ = usage_level(items, maxitems);
    items * itemsize
}
pub fn glob_usage(itemstorage: i64, _maxstorage: i64) -> i64 { itemstorage }

#[derive(Debug, Clone, PartialEq)]
pub struct BspSizeRow { pub name: &'static str, pub items: i64, pub maxitems: i64, pub bytes: i64, pub level: UsageLevel }
/// Pure core of `Mod_PrintBSPFileSizes_f` (Messages stripped by caller).
pub fn bsp_file_sizes(m: &BrushModel) -> (Vec<BspSizeRow>, i64) {
    let xt = m.version == XTBSP_VERSION;
    let clipmax = if xt { (MAX_MAP_CLIPNODES * 3) as i64 } else { MAX_MAP_CLIPNODES as i64 };
    let rows_raw: [(&str, i64, i64, i64); 11] = [
        ("models", m.submodels.len() as i64, MAX_MAP_MODELS as i64, DMODEL_SIZE as i64),
        ("planes", m.planes.len() as i64, MAX_MAP_PLANES as i64, DPLANE_SIZE as i64),
        ("vertexes", m.vertexes.len() as i64, MAX_MAP_VERTS as i64, DVERTEX_SIZE as i64),
        ("nodes", m.nodes.len() as i64, MAX_MAP_NODES as i64, DNODE_SIZE as i64),
        ("texinfos", m.texinfo.len() as i64, MAX_MAP_TEXINFO as i64, DTEXINFO_SIZE as i64),
        ("faces", m.surfaces.len() as i64, MAX_MAP_FACES as i64, DFACE_SIZE as i64),
        ("clipnodes", m.numclipnodes as i64, clipmax, DCLIPNODE_SIZE as i64),
        ("leaves", m.leafs.len() as i64, MAX_MAP_LEAFS as i64, DLEAF_SIZE as i64),
        ("marksurfaces", m.marksurfaces.len() as i64, MAX_MAP_MARKSURFACES as i64, DMARKFACE_SIZE as i64),
        ("surfedges", m.surfedges.len() as i64, MAX_MAP_SURFEDGES as i64, DSURFEDGE_SIZE as i64),
        ("edges", m.edges.len() as i64, MAX_MAP_EDGES as i64, DEDGE_SIZE as i64),
    ];
    let mut rows = Vec::new();
    let mut total = 0i64;
    for (name, items, maxitems, sz) in rows_raw {
        let bytes = array_usage(items, maxitems, sz);
        total += bytes;
        rows.push(BspSizeRow { name, items, maxitems, bytes, level: usage_level(items, maxitems).1 });
    }
    for (name, items, maxitems) in [
        ("texdata", m.world.texdatasize, MAX_MAP_MIPTEX),
        ("lightdata", m.world.litdatasize, MAX_MAP_LIGHTING),
        ("deluxemap", m.world.vecdatasize, MAX_MAP_LIGHTING),
        ("visdata", m.world.visdatasize, MAX_MAP_VISIBILITY),
        ("entdata", m.world.entdatasize, MAX_MAP_ENTSTRING),
    ] {
        let _ = glob_usage(items as i64, maxitems as i64);
        total += items as i64;
        rows.push(BspSizeRow { name, items: items as i64, maxitems: maxitems as i64, bytes: items as i64, level: usage_level(items as i64, maxitems as i64).1 });
    }
    (rows, total)
}

// ---------------------------------------------------------------- entity lump
fn next_token(s: &[u8], pos: &mut usize) -> Option<String> {
    let len = s.len();
    loop {
        while *pos < len && (s[*pos] as char).is_whitespace() { *pos += 1; }
        if *pos + 1 < len && s[*pos] == b'/' && s[*pos + 1] == b'/' {
            while *pos < len && s[*pos] != b'\n' { *pos += 1; }
            continue;
        }
        break;
    }
    if *pos >= len || s[*pos] == 0 { return None; } // C strings are NUL-terminated
    if s[*pos] == b'"' {
        *pos += 1;
        let start = *pos;
        while *pos < len && s[*pos] != b'"' && s[*pos] != 0 { *pos += 1; }
        let tok = String::from_utf8_lossy(&s[start..*pos]).into_owned();
        if *pos < len && s[*pos] == b'"' { *pos += 1; }
        return Some(tok);
    }
    let start = *pos;
    while *pos < len && s[*pos] != 0 && !(s[*pos] as char).is_whitespace() { *pos += 1; }
    Some(String::from_utf8_lossy(&s[start..*pos]).into_owned())
}
/// `FS_FileBase`: strip directory and final extension.
pub fn file_base(path: &str) -> String {
    let base = path.rsplit(['/', '\\']).next().unwrap_or(path);
    match base.rfind('.') {
        Some(i) if i > 0 => base[..i].to_string(),
        _ => base.to_string(),
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct EntitiesInfo {
    pub wadlist: Vec<String>,
    pub mapversion: Option<i32>,
    pub message: Option<String>,
}
/// Worldspawn scan of `Mod_LoadEntities` (tokens must strictly alternate).
pub fn parse_entities_info(entities: &[u8]) -> ModResult<EntitiesInfo> {
    let mut info = EntitiesInfo::default();
    let mut pos = 0usize;
    while let Some(tok) = next_token(entities, &mut pos) {
        if tok != "{" { return Err(ModError::MalformedEntities("expected {")); }
        loop {
            let key = next_token(entities, &mut pos).ok_or(ModError::MalformedEntities("EOF without }"))?;
            if key == "}" { break; }
            let val = next_token(entities, &mut pos).ok_or(ModError::MalformedEntities("EOF without }"))?;
            if val == "}" { return Err(ModError::MalformedEntities("} without data")); }
            if key.eq_ignore_ascii_case("wad") {
                for part in val.split(';') {
                    if part.is_empty() { continue; }
                    if info.wadlist.len() >= 256 { break; }
                    info.wadlist.push(file_base(part));
                }
            } else if key.eq_ignore_ascii_case("mapversion") {
                info.mapversion = val.trim().parse::<i32>().ok();
            } else if key.eq_ignore_ascii_case("message") {
                info.message = Some(val);
            }
        }
    }
    Ok(info)
}

/// `Mod_FindModelOrigin`: origin of the first entity whose `model` matches.
pub fn find_model_origin(entities: &[u8], modelname: &str) -> ModResult<Vec3> {
    let mut origin = [0.0f32; 3];
    let mut pos = 0usize;
    while let Some(tok) = next_token(entities, &mut pos) {
        if tok != "{" { return Err(ModError::MalformedEntities("expected {")); }
        let (mut model_found, mut origin_found) = (false, false);
        origin = [0.0; 3];
        loop {
            let key = next_token(entities, &mut pos).ok_or(ModError::MalformedEntities("EOF without }"))?;
            if key == "}" { break; }
            let val = next_token(entities, &mut pos).ok_or(ModError::MalformedEntities("EOF without }"))?;
            if val == "}" { return Err(ModError::MalformedEntities("} without data")); }
            if key.eq_ignore_ascii_case("model") && val.eq_ignore_ascii_case(modelname) { model_found = true; }
            if key.eq_ignore_ascii_case("origin") {
                let parts: Vec<f32> = val.split_whitespace().filter_map(|p| p.parse().ok()).collect();
                for i in 0..3.min(parts.len()) { origin[i] = parts[i]; }
                origin_found = true;
            }
        }
        let _ = origin_found;
        if model_found { break; }
    }
    Ok(origin)
}

// ---------------------------------------------------------------- surface helpers
/// Name-derived surface flags from `Mod_LoadSurfaces` (texture names are
/// lower-cased at load, as in C). Returns (flags minus PLANEBACK, reflects).
pub fn surface_flags_for_texture(name: &str, tex_flags: i32, build_surfmeshes: bool, _plane_back: bool) -> (i32, bool) {
    let mut flags = 0i32;
    let mut reflect = false;
    if name.starts_with("sky") { flags |= SURF_DRAWTILED | SURF_DRAWSKY; }
    if (name.starts_with('*') && !name.eq_ignore_ascii_case("*default")) || name.starts_with('!') {
        flags |= SURF_DRAWTURB | SURF_DRAWTILED;
        if !build_surfmeshes { flags |= SURF_NOCULL; }
    }
    if name.starts_with("water") || name.len() >= 5 && name[..5].eq_ignore_ascii_case("laser") {
        flags |= SURF_DRAWTURB | SURF_DRAWTILED | SURF_NOCULL;
    }
    if name.starts_with("scroll") { flags |= SURF_CONVEYOR; }
    if name.starts_with("{scroll") { flags |= SURF_CONVEYOR | SURF_TRANSPARENT; }
    if name.starts_with("reflect") || name.starts_with("!reflect") {
        flags |= SURF_REFLECT;
        reflect = true;
    }
    if name.starts_with('{') { flags |= SURF_TRANSPARENT; }
    if tex_flags & TEX_SPECIAL != 0 { flags |= SURF_DRAWTILED; }
    (flags, reflect)
}

fn surf_vertex(model_parts: (&[MVertex], &[MEdge], &[i32]), surf_firstedge: i32, i: i32) -> Option<Vec3> {
    let (verts, edges, surfedges) = model_parts;
    let e = *surfedges.get((surf_firstedge + i) as usize)?;
    if e >= edges.len() as i32 || e <= -(edges.len() as i32) { return None; }
    let edge = &edges[e.unsigned_abs() as usize];
    let vi = if e >= 0 { edge.v[0] } else { edge.v[1] };
    verts.get(vi as usize).map(|v| v.position)
}

/// `Mod_CalcSurfaceBounds`: (mins, maxs, origin) — stops at first bad edge.
pub fn calc_surface_bounds(parts: (&[MVertex], &[MEdge], &[i32]), firstedge: i32, numedges: i32) -> (Vec3, Vec3, Vec3) {
    let (mut mins, mut maxs) = clear_bounds();
    for i in 0..numedges {
        let Some(v) = surf_vertex(parts, firstedge, i) else { break };
        add_point_to_bounds(v, &mut mins, &mut maxs);
    }
    (mins, maxs, vec_average(mins, maxs))
}

/// `Mod_CalcSurfaceExtents`: (texturemins, extents) — skips bad edges.
pub fn calc_surface_extents(parts: (&[MVertex], &[MEdge], &[i32]), firstedge: i32, numedges: i32, texinfo: &MTexInfo, lm_sample_size: i32) -> ([i16; 2], [i16; 2]) {
    let lm = lm_sample_size.max(1) as f32;
    let (mut mins, mut maxs) = ([999999.0f32; 2], [-999999.0f32; 2]);
    for i in 0..numedges {
        let Some(v) = surf_vertex(parts, firstedge, i) else { continue };
        for j in 0..2 {
            let val = dot3(v, [texinfo.vecs[j][0], texinfo.vecs[j][1], texinfo.vecs[j][2]]) + texinfo.vecs[j][3];
            if val < mins[j] { mins[j] = val; }
            if val > maxs[j] { maxs[j] = val; }
        }
    }
    let mut tm = [0i16; 2];
    let mut ex = [0i16; 2];
    for i in 0..2 {
        let bmins = (mins[i] / lm).floor() as i32;
        let bmaxs = (maxs[i] / lm).ceil() as i32;
        tm[i] = (bmins as f32 * lm) as i16;
        ex[i] = ((bmaxs - bmins) as f32 * lm) as i16;
    }
    (tm, ex)
}

// ---------------------------------------------------------------- texture anim sequencing
fn sequence_anims(textures: &mut [TextureInfo], prefix: u8, detail: bool) {
    let n = textures.len();
    for i in 0..n {
        if textures[i].name.as_bytes().first() != Some(&prefix) { continue; }
        if textures[i].anim_next.is_some() { continue; }
        let first = textures[i].name.as_bytes().get(1).copied().unwrap_or(0);
        let mut anims: [Option<usize>; 10] = [None; 10];
        let mut altanims: [Option<usize>; 10] = [None; 10];
        let (mut max, mut altmax) = (0usize, 0usize);
        let suffix = textures[i].name[2.min(textures[i].name.len())..].to_string();
        if (b'0'..=b'9').contains(&first) {
            let idx = (first - b'0') as usize;
            anims[idx] = Some(i);
            max = idx + 1;
        } else if !detail && (b'a'..=b'j').contains(&first) {
            let idx = (first - b'a') as usize;
            altanims[idx] = Some(i);
            altmax = idx + 1;
        } else {
            continue; // C: Host_MapDesignError (non-fatal by default)
        }
        for j in (i + 1)..n {
            if textures[j].name.as_bytes().first() != Some(&prefix) { continue; }
            let tname = &textures[j].name;
            if tname.len() < 2 || &tname[2..] != suffix.as_str() { continue; }
            let c = tname.as_bytes()[1];
            if (b'0'..=b'9').contains(&c) {
                let num = (c - b'0') as usize;
                anims[num] = Some(j);
                max = max.max(num + 1);
            } else if !detail && (b'a'..=b'j').contains(&c) {
                let num = (c - b'a') as usize;
                altanims[num] = Some(j);
                altmax = altmax.max(num + 1);
            }
        }
        let link = |textures: &mut [TextureInfo], frames: [Option<usize>; 10], count: usize, alt: [Option<usize>; 10], alt_count: usize, sign: i32| {
            if count == 0 { return; }
            for j in 0..count {
                let Some(idx) = frames[j] else { continue }; // missing frame: C logs, skips
                textures[idx].anim_total = sign * (count as i32 * ANIM_CYCLE);
                textures[idx].anim_min = j as i32 * ANIM_CYCLE;
                textures[idx].anim_max = (j as i32 + 1) * ANIM_CYCLE;
                textures[idx].anim_next = frames[(j + 1) % count];
                if alt_count > 0 { textures[idx].alternate_anims = alt[0]; }
            }
        };
        link(textures, anims, max, altanims, altmax, if detail { -1 } else { 1 });
        if !detail { link(textures, altanims, altmax, anims, max, 1); }
    }
}

// ---------------------------------------------------------------- per-lump loaders (byte-exact)
fn load_planes(slice: &[u8]) -> ModResult<Vec<MPlane>> {
    let count = check_lump_len(slice.len(), DPLANE_SIZE, "planes")?;
    if count < 1 { return Err(ModError::NoPlanes); }
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let d = parse_dplane(slice, i * DPLANE_SIZE)?;
        let mut signbits = 0u8;
        for j in 0..3 { if d.normal[j] < 0.0 { signbits |= 1 << j; } }
        out.push(MPlane { normal: d.normal, dist: d.dist, typ: d.typ as u8, signbits });
    }
    Ok(out)
}
fn load_vertexes(slice: &[u8]) -> ModResult<Vec<MVertex>> {
    let count = check_lump_len(slice.len(), DVERTEX_SIZE, "vertexes")?;
    let mut out = Vec::with_capacity(count);
    for i in 0..count { out.push(MVertex { position: rd_vec3(slice, i * DVERTEX_SIZE, "dvertex.point")? }); }
    Ok(out)
}
fn load_edges(slice: &[u8]) -> ModResult<Vec<MEdge>> {
    let count = check_lump_len(slice.len(), DEDGE_SIZE, "edges")?;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        out.push(MEdge { v: [rd_u16(slice, i * DEDGE_SIZE, "dedge.v")?, rd_u16(slice, i * DEDGE_SIZE + 2, "dedge.v")?], cached_edge_offset: 0 });
    }
    Ok(out)
}
fn load_surfedges(slice: &[u8]) -> ModResult<Vec<i32>> {
    let count = check_lump_len(slice.len(), DSURFEDGE_SIZE, "surfedges")?;
    let mut out = Vec::with_capacity(count);
    for i in 0..count { out.push(rd_i32(slice, i * DSURFEDGE_SIZE, "dsurfedge")?); }
    Ok(out)
}
fn load_marksurfaces(slice: &[u8], numsurfaces: usize) -> ModResult<Vec<u16>> {
    let count = check_lump_len(slice.len(), DMARKFACE_SIZE, "marksurfaces")?;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let j = rd_i16(slice, i * DMARKFACE_SIZE, "dmarkface")? as i32;
        if j < 0 || j as usize >= numsurfaces { return Err(ModError::BadMarkSurface { index: j, count: numsurfaces }); }
        out.push(j as u16);
    }
    Ok(out)
}
fn load_clipnodes(slice: &[u8]) -> ModResult<Vec<DClipNodeDisk>> {
    let count = check_lump_len(slice.len(), DCLIPNODE_SIZE, "clipnodes")?;
    let mut out = Vec::with_capacity(count);
    for i in 0..count { out.push(parse_dclipnode(slice, i * DCLIPNODE_SIZE)?); }
    Ok(out)
}
fn load_submodels(slice: &[u8], loading: bool) -> ModResult<(Vec<SubModel>, i32)> {
    let raw_count = check_lump_len(slice.len(), DMODEL_SIZE, "models")?;
    if raw_count < 1 { return Err(ModError::NoSubmodels); }
    // C recovers by truncating at MAX_MAP_MODELS.
    let count = raw_count.min(MAX_MAP_MODELS);
    let mut out = Vec::with_capacity(count);
    let mut max_surfaces = 0i32;
    for i in 0..count {
        let d = parse_dmodel(slice, i * DMODEL_SIZE)?;
        let mut sm = SubModel {
            mins: [d.mins[0] - 1.0, d.mins[1] - 1.0, d.mins[2] - 1.0],
            maxs: [d.maxs[0] + 1.0, d.maxs[1] + 1.0, d.maxs[2] + 1.0],
            origin: d.origin,
            headnode: d.headnode,
            visleafs: d.visleafs,
            firstface: d.firstface,
            numfaces: d.numfaces,
        };
        if i != 0 && loading {
            if vec_is_null(sm.origin) { sm.origin = vec_average(sm.mins, sm.maxs); }
            max_surfaces = max_surfaces.max(sm.numfaces);
        }
        out.push(sm);
    }
    Ok((out, max_surfaces))
}

// ---------------------------------------------------------------- Mod_LoadBrushModel
/// Full brush-model load. `name` is the model slot name (e.g. "maps/x.bsp");
/// `loader` receives raw mip bytes (GL upload hook, default returns 0).
pub fn load_brush_model(
    buf: &[u8],
    name: &str,
    ctx: &LoadContext,
    loader: &dyn TextureLoader,
    deluxe_source: Option<&dyn ByteSource>,
) -> ModResult<BrushModel> {
    let header = parse_dheader(buf)?;
    let raw_version = header.version;
    let (version0, sample_size) = match raw_version {
        28 => (Q1BSP_VERSION, 16),
        Q1BSP_VERSION | HLBSP_VERSION => (raw_version, 16),
        XTBSP_VERSION => (raw_version, 8),
        other => return Err(ModError::BadVersion { found: other, expected: HLBSP_VERSION }),
    };
    if !ctx.loading && ctx.prev_lm_sample_size != 0 && ctx.prev_lm_sample_size != sample_size {
        return Err(ModError::SampleSizeMismatch { model: version0, world: ctx.prev_world_version });
    }
    let lump = |idx: usize| -> ModResult<&[u8]> {
        header.lumps.get(idx).ok_or(ModError::Truncated { what: "dheader.lumps", need: idx + 1, have: header.lumps.len() })?
            .slice(buf, "lump")
    };
    let lump_hdr = |idx: usize| -> ModResult<Dlump> {
        header.lumps.get(idx).copied().ok_or(ModError::Truncated { what: "dheader.lumps", need: idx + 1, have: header.lumps.len() })
    };

    // entities + planes (BlueShift swapped-lump heuristic)
    let ent_lump = lump_hdr(LUMP_ENTITIES)?;
    let swapped = ent_lump.fileofs <= 1024 && ent_lump.filelen % DPLANE_SIZE as i32 == 0;
    let (ent_idx, plane_idx) = if swapped { (LUMP_PLANES, LUMP_ENTITIES) } else { (LUMP_ENTITIES, LUMP_PLANES) };
    let entities: Vec<u8> = lump(ent_idx)?.to_vec();
    let planes = load_planes(lump(plane_idx)?)?;

    // worldspawn info (only meaningful when loading the world; C parses only then)
    let mut world = WorldInfo {
        version: if ctx.loading { version0 } else { ctx.prev_world_version },
        lm_sample_size: if ctx.loading { sample_size } else { ctx.prev_lm_sample_size },
        block_size: if ctx.large_lightmaps { BLOCK_SIZE_MAX } else { BLOCK_SIZE_DEFAULT },
        ..Default::default()
    };
    if ctx.loading {
        world.entdatasize = entities.len();
        let info = parse_entities_info(&entities)?;
        world.mapversion = info.mapversion.unwrap_or(0);
        world.message = info.message.unwrap_or_default();
        // wadlist returned in model below via re-parse (kept simple)
        let _ = info;
    }
    let wadlist = if ctx.loading { parse_entities_info(&entities).map(|i| i.wadlist).unwrap_or_default() } else { Vec::new() };

    // Half-Life alpha: BSP29 + mapversion 220 + RGB lighting => treat as 30.
    let mut version = version0;
    if world.version <= 29 && world.mapversion == 220 && lump_hdr(LUMP_LIGHTING)?.filelen % 3 == 0 {
        version = HLBSP_VERSION;
        world.version = HLBSP_VERSION;
    }

    let vertexes = load_vertexes(lump(LUMP_VERTEXES)?);
    let mut world_bounds = clear_bounds();
    let vertexes = vertexes?;
    if ctx.loading {
        for v in &vertexes { add_point_to_bounds(v.position, &mut world_bounds.0, &mut world_bounds.1); }
        world.size = [world_bounds.1[0] - world_bounds.0[0], world_bounds.1[1] - world_bounds.0[1], world_bounds.1[2] - world_bounds.0[2]];
        for i in 0..3 { world_bounds.0[i] -= 1.0; world_bounds.1[i] += 1.0; }
        world.mins = world_bounds.0;
        world.maxs = world_bounds.1;
    }
    let edges = load_edges(lump(LUMP_EDGES)?)?;
    let surfedges = load_surfedges(lump(LUMP_SURFEDGES)?)?;

    // textures (Mod_LoadTextures minus GL/material resolution)
    if ctx.loading { world.texdatasize = lump_hdr(LUMP_TEXTURES)?.filelen.max(0) as usize; world.has_mirrors = false; world.sky_sphere = false; }
    let mut textures: Vec<TextureInfo> = Vec::new();
    let tex_lump = lump(LUMP_TEXTURES)?;
    if !tex_lump.is_empty() {
        let num = rd_i32(tex_lump, 0, "dmiptexlump.nummiptex")?;
        if num < 0 { return Err(ModError::BadMiptex { index: num, numtextures: 0 }); }
        for i in 0..num as usize {
            let off = rd_i32(tex_lump, 4 + i * 4, "dmiptexlump.dataofs")?;
            if off == -1 {
                textures.push(TextureInfo { name: "*default".to_string(), width: 16, height: 16, gl_texturenum: 0, fb_texturenum: 0, nm_texturenum: 0, anim_total: 0, anim_min: 0, anim_max: 0, anim_next: None, alternate_anims: None });
                continue;
            }
            if off < 0 { return Err(ModError::BadMiptex { index: off, numtextures: num as usize }); }
            let mt = MipTex::parse(tex_lump, off as usize)?;
            let mut tname = mt.name_str().to_lowercase();
            if tname.is_empty() { tname = format!("miptex_{i}"); }
            let raw = tex_lump.get(off as usize..).unwrap_or(&[]);
            let gl = loader.load_mip(&tname, mt.width, mt.height, mt.offsets, raw);
            textures.push(TextureInfo { name: tname, width: mt.width, height: mt.height, gl_texturenum: gl, fb_texturenum: 0, nm_texturenum: 0, anim_total: 0, anim_min: 0, anim_max: 0, anim_next: None, alternate_anims: None });
        }
        sequence_anims(&mut textures, b'+', false);
        sequence_anims(&mut textures, b'-', true);
    }

    // lighting
    let light_slice = lump(LUMP_LIGHTING)?;
    let mut lightdata: Vec<Color24> = Vec::new();
    if light_slice.is_empty() {
        if ctx.loading { world.litdatasize = 0; world.vecdatasize = 0; }
    } else {
        if ctx.loading { world.litdatasize = light_slice.len(); }
        if version == Q1BSP_VERSION {
            lightdata = light_slice.iter().map(|&d| Color24 { r: d, g: d, b: d }).collect();
        } else {
            let mut i = 0;
            while i < light_slice.len() {
                let g = |k: usize| light_slice.get(i + k).copied().unwrap_or(0);
                lightdata.push(Color24 { r: g(0), g: g(1), b: g(2) });
                i += 3;
            }
        }
    }
    // deluxemap (.dlit sidecar, Mod_LoadDeluxemap)
    let mut deluxedata: Vec<Color24> = Vec::new();
    if ctx.loading && ctx.load_deluxe && !lightdata.is_empty() {
        if let Some(src) = deluxe_source {
            let model_base = file_base(name);
            let path = format!("maps/{model_base}.dlit");
            if let Ok(bytes) = src.load(&path) {
                if bytes.len() >= 8 && rd_u32(&bytes, 0, "dlit.id").unwrap_or(0) == IDDELUXEMAPHEADER && rd_i32(&bytes, 4, "dlit.version").unwrap_or(0) == DELUXEMAP_VERSION {
                    let body = &bytes[8..];
                    if body.len() == world.litdatasize {
                        let mut i = 0;
                        while i < body.len() {
                            let g = |k: usize| body.get(i + k).copied().unwrap_or(0);
                            deluxedata.push(Color24 { r: g(0), g: g(1), b: g(2) });
                            i += 3;
                        }
                        world.vecdatasize = body.len();
                    }
                }
            }
        }
    }

    // visibility (world only in C)
    let mut visdata: Vec<u8> = Vec::new();
    if ctx.loading {
        let vis = lump(LUMP_VISIBILITY)?;
        if vis.is_empty() { world.visdatasize = 0; } else { visdata = vis.to_vec(); world.visdatasize = vis.len(); }
    }

    // texinfo
    let tex_slice = lump(LUMP_TEXINFO)?;
    let tex_count = check_lump_len(tex_slice.len(), DTEXINFO_SIZE, "texinfo")?;
    let mut texinfo: Vec<MTexInfo> = Vec::with_capacity(tex_count);
    for i in 0..tex_count {
        let d = parse_dtexinfo(tex_slice, i * DTEXINFO_SIZE)?;
        let len1 = vec_len3([d.vecs[0][0], d.vecs[0][1], d.vecs[0][2]]);
        let len2 = vec_len3([d.vecs[1][0], d.vecs[1][1], d.vecs[1][2]]);
        let avg = (len1 + len2) * 0.5;
        let mipadjust = if avg < 0.32 { 4.0 } else if avg < 0.49 { 3.0 } else if avg < 0.99 { 2.0 } else { 1.0 };
        if d.miptex < 0 || d.miptex as usize > textures.len() || (textures.is_empty() && d.miptex != 0) || d.miptex as usize >= textures.len() && !textures.is_empty() && d.miptex as usize == textures.len() {
            // C errors on <0 or >numtextures (== is its OOB bug; strict here)
            if d.miptex < 0 || d.miptex as usize >= textures.len() {
                return Err(ModError::BadMiptex { index: d.miptex, numtextures: textures.len() });
            }
        }
        texinfo.push(MTexInfo { vecs: d.vecs, mipadjust, texture: d.miptex as usize, flags: d.flags });
    }

    // faces
    let face_slice = lump(LUMP_FACES)?;
    let face_count = check_lump_len(face_slice.len(), DFACE_SIZE, "faces")?;
    let mut surfaces: Vec<MSurface> = Vec::with_capacity(face_count);
    let mut has_mirrors = world.has_mirrors;
    for i in 0..face_count {
        let d = parse_dface(face_slice, i * DFACE_SIZE)?;
        if d.firstedge + d.numedges as i32 > surfedges.len() as i32 {
            surfaces.push(MSurface::default()); // C: log + continue (zeroed)
            continue;
        }
        let plane_idx = d.planenum as usize;
        if plane_idx >= planes.len() { return Err(ModError::BadPlaneIndex { index: plane_idx as i32, count: planes.len() }); }
        let ti_idx = d.texinfo as usize;
        let Some(ti) = texinfo.get(ti_idx) else { return Err(ModError::BadTexinfoIndex { index: d.texinfo as i32 }) };
        let tex_name = textures.get(ti.texture).map(|t| t.name.clone()).unwrap_or_default();
        let plane_back = d.side != 0;
        let (mut flags, reflect) = surface_flags_for_texture(&tex_name, ti.flags, ctx.build_surfmeshes, plane_back);
        if plane_back { flags |= SURF_PLANEBACK; }
        if reflect { has_mirrors = true; }
        let light_sample_ofs = if !lightdata.is_empty() && d.lightofs != -1 {
            if d.lightofs < 0 { return Err(ModError::BadMarkSurface { index: d.lightofs, count: lightdata.len() }); }
            Some(if version >= HLBSP_VERSION { (d.lightofs / 3) as usize } else { d.lightofs as usize })
        } else { None };
        let mut surf = MSurface {
            plane: plane_idx,
            flags,
            firstedge: d.firstedge,
            numedges: d.numedges as i32,
            texinfo: ti_idx,
            styles: d.styles,
            light_sample_ofs,
            ..Default::default()
        };
        let parts = (&vertexes[..], &edges[..], &surfedges[..]);
        let ti_ref = &texinfo[ti_idx];
        let (tm, ex) = calc_surface_extents(parts, surf.firstedge, surf.numedges, ti_ref, world.lm_sample_size);
        surf.texturemins = tm;
        surf.extents = ex;
        surfaces.push(surf);
    }
    world.has_mirrors = has_mirrors;

    let marksurfaces = load_marksurfaces(lump(LUMP_MARKSURFACES)?, surfaces.len())?;

    // leafs (after marksurfaces; underwater mutation needs marksurfaces)
    let leaf_slice = lump(LUMP_LEAFS)?;
    let leaf_count = check_lump_len(leaf_slice.len(), DLEAF_SIZE, "leafs")?;
    if leaf_count < 1 { return Err(ModError::NoLeafs); }
    let mut leafs: Vec<MLeaf> = Vec::with_capacity(leaf_count);
    for i in 0..leaf_count {
        let d = parse_dleaf(leaf_slice, i * DLEAF_SIZE)?;
        let vis_ofs = if d.visofs == -1 { None } else {
            if d.visofs < 0 || d.visofs as usize >= visdata.len() && !visdata.is_empty() || visdata.is_empty() && d.visofs != -1 {
                return Err(ModError::BadVisOfs { ofs: d.visofs, len: visdata.len() });
            }
            Some(d.visofs as usize)
        };
        leafs.push(MLeaf {
            contents: d.contents,
            visframe: 0,
            minmaxs: [d.mins[0] as f32, d.mins[1] as f32, d.mins[2] as f32, d.maxs[0] as f32, d.maxs[1] as f32, d.maxs[2] as f32],
            parent: None,
            compressed_vis_ofs: vis_ofs,
            compressed_pas_ofs: None,
            firstmarksurface: d.firstmarksurface as usize,
            nummarksurfaces: d.nummarksurfaces as i32,
            ambient_sound_level: d.ambient_level,
        });
    }
    if leafs[0].contents != CONTENTS_SOLID { return Err(ModError::Leaf0NotSolid); }
    // underwater: non-empty leafs mark their surfaces, kill reflection
    for leaf in leafs.iter().map(|l| (l.contents, l.firstmarksurface, l.nummarksurfaces)).collect::<Vec<_>>() {
        let (contents, first, num) = leaf;
        if contents != CONTENTS_EMPTY {
            for j in 0..num.max(0) as usize {
                let Some(&si) = marksurfaces.get(first + j) else { return Err(ModError::BadMarkSurface { index: (first + j) as i32, count: marksurfaces.len() }) };
                let s = &mut surfaces[si as usize];
                s.flags |= SURF_UNDERWATER;
                s.flags &= !SURF_REFLECT;
            }
        }
    }

    // nodes
    let node_slice = lump(LUMP_NODES)?;
    let node_count = check_lump_len(node_slice.len(), DNODE_SIZE, "nodes")?;
    if node_count < 1 { return Err(ModError::NoNodes); }
    let mut nodes: Vec<MNode> = Vec::with_capacity(node_count);
    for i in 0..node_count {
        let d = parse_dnode(node_slice, i * DNODE_SIZE)?;
        if d.planenum < 0 || d.planenum as usize >= planes.len() {
            return Err(ModError::BadPlaneIndex { index: d.planenum, count: planes.len() });
        }
        let mut children = [TreeRef::Leaf(0); 2];
        for j in 0..2 {
            let p = d.children[j];
            if p >= 0 {
                if p as usize >= node_count { return Err(ModError::BadNodeIndex { index: p as i32, count: node_count }); }
                children[j] = TreeRef::Node(p as usize);
            } else {
                let li = (-1 - p as i32) as usize;
                if li >= leafs.len() { return Err(ModError::BadLeafIndex { index: li as i32, count: leafs.len() }); }
                children[j] = TreeRef::Leaf(li);
            }
        }
        nodes.push(MNode {
            contents: 0,
            visframe: 0,
            minmaxs: [d.mins[0] as f32, d.mins[1] as f32, d.mins[2] as f32, d.maxs[0] as f32, d.maxs[1] as f32, d.maxs[2] as f32],
            parent: None,
            plane: d.planenum as usize,
            children,
            firstsurface: d.firstface,
            numsurfaces: d.numfaces,
        });
    }
    set_parents(&mut nodes, &mut leafs)?;

    // clipnodes (+ hulls) and submodels
    let mut hulls: [Hull; MAX_MAP_HULLS] = Default::default();
    let numclipnodes: i32;
    let fill_hull = |hull: &mut Hull, clip: Vec<DClipNodeDisk>, idx: usize, ctx: &LoadContext, world: &mut WorldInfo| {
        hull.lastclipnode = hull.clipnodes.len() as i32 - 1;
        hull.clipnodes = clip;
        hull.firstclipnode = 0;
        hull.clip_mins = ctx.hull_mins[idx];
        hull.clip_maxs = ctx.hull_maxs[idx];
        world.hull_sizes[idx] = [hull.clip_maxs[0] - hull.clip_mins[0], hull.clip_maxs[1] - hull.clip_mins[1], hull.clip_maxs[2] - hull.clip_mins[2]];
    };
    if version == XTBSP_VERSION {
        let c1 = load_clipnodes(lump(LUMP_CLIPNODES)?)?;
        let c2 = load_clipnodes(lump(LUMP_CLIPNODES2)?)?;
        let c3 = load_clipnodes(lump(LUMP_CLIPNODES3)?)?;
        numclipnodes = (c1.len() + c2.len() + c3.len()) as i32;
        fill_hull(&mut hulls[1], c1, 1, ctx, &mut world);
        fill_hull(&mut hulls[2], c2, 2, ctx, &mut world);
        fill_hull(&mut hulls[3], c3, 3, ctx, &mut world);
    } else {
        let c = load_clipnodes(lump(LUMP_CLIPNODES)?)?;
        numclipnodes = c.len() as i32;
        for idx in 1..=3 { fill_hull(&mut hulls[idx], c.clone(), idx, ctx, &mut world); }
    }

    let (submodels, max_surfaces) = load_submodels(lump(LUMP_MODELS)?, ctx.loading)?;

    // hull0 from drawing nodes (Mod_MakeHull0)
    {
        let mut clip0 = Vec::with_capacity(nodes.len());
        for n in &nodes {
            let mut children = [0i16; 2];
            for j in 0..2 {
                children[j] = match n.children[j] {
                    TreeRef::Leaf(li) => leafs[li].contents as i16,
                    TreeRef::Node(ni) => ni as i16,
                };
            }
            clip0.push(DClipNodeDisk { planenum: n.plane as i32, children });
        }
        hulls[0].lastclipnode = clip0.len() as i32 - 1;
        hulls[0].clipnodes = clip0;
        hulls[0].firstclipnode = 0;
    }

    // per-submodel tail loop (bounds/radius/flags/origin-brush, water CSG)
    let mut views: Vec<SubModelView> = Vec::with_capacity(submodels.len());
    let mut final_numleafs = leafs.len() as i32;
    for (i, bm) in submodels.iter().enumerate() {
        let mut flags = 0i32;
        let mut origin = bm.origin;
        if i != 0 {
            if origin[0] == 0.0 && origin[1] == 0.0 { flags |= MODEL_HAS_ORIGIN; }
            origin = find_model_origin(&entities, &format!("*{i}"))?;
            if !vec_is_null(origin) { flags |= MODEL_HAS_ORIGIN; }
        }
        for j in 0..bm.numfaces.max(0) as usize {
            let si = bm.firstface as i64 + j as i64;
            if si < 0 || si as usize >= surfaces.len() { continue; }
            let s = &mut surfaces[si as usize];
            if s.flags & SURF_CONVEYOR != 0 { flags |= MODEL_CONVEYOR; }
            if s.flags & SURF_DRAWTURB != 0 {
                flags |= MODEL_LIQUID;
                let plane_typ = planes[s.plane].typ;
                if plane_typ == PLANE_Z {
                    let (mins, maxs, _) = calc_surface_bounds((&vertexes[..], &edges[..], &surfedges[..]), s.firstedge, s.numedges);
                    let _ = (mins, maxs);
                    // info->mins[2] == bm->mins[2]+1 test needs extra surf bounds;
                    // approximated with the surface bounds mins z (see SUMMARY).
                    let (smins, _, _) = calc_surface_bounds((&vertexes[..], &edges[..], &surfedges[..]), s.firstedge, s.numedges);
                    if smins[2] == bm.mins[2] + 1.0 { s.flags |= SURF_WATERCSG; }
                } else {
                    s.flags |= SURF_WATERCSG;
                }
            }
        }
        final_numleafs = bm.visleafs;
        views.push(SubModelView {
            mins: bm.mins,
            maxs: bm.maxs,
            origin,
            headnode: bm.headnode,
            firstmodelsurface: bm.firstface,
            nummodelsurfaces: bm.numfaces,
            radius: radius_from_bounds(bm.mins, bm.maxs),
            numleafs: bm.visleafs,
            flags,
        });
        for j in 0..MAX_MAP_HULLS { hulls[j].firstclipnode = bm.headnode[j]; }
    }
    let (mins, maxs, radius, flags) = views.last().map(|v| (v.mins, v.maxs, v.radius, v.flags)).unwrap_or(([0.0; 3], [0.0; 3], 0.0, 0));

    Ok(BrushModel {
        name: name.to_string(),
        version,
        world,
        submodels,
        submodel_views: views,
        planes,
        leafs,
        vertexes,
        edges,
        nodes,
        texinfo,
        surfaces,
        surfedges,
        marksurfaces,
        textures,
        visdata,
        pas_data: Vec::new(),
        lightdata,
        deluxedata,
        entities,
        hulls,
        numclipnodes,
        numframes: 2,
        numleafs: final_numleafs,
        mins,
        maxs,
        radius,
        flags,
        wadlist,
        max_surfaces,
    })
}

fn set_parents(nodes: &mut [MNode], leafs: &mut [MLeaf]) -> ModResult<()> {
    // Mod_SetParent iterative (C recurses the BSP tree from node 0).
    let mut stack: Vec<(TreeRef, Option<usize>)> = vec![(TreeRef::Node(0), None)];
    let cap = (nodes.len() + leafs.len() + 2) * 2;
    let mut steps = 0usize;
    while let Some((cur, parent)) = stack.pop() {
        steps += 1;
        if steps > cap { return Err(ModError::TreeCycle); }
        match cur {
            TreeRef::Node(ni) => {
                let Some(n) = nodes.get_mut(ni) else { return Err(ModError::BadNodeIndex { index: ni as i32, count: nodes.len() }) };
                n.parent = parent;
                let ch = n.children;
                if n.contents >= 0 {
                    stack.push((ch[1], Some(ni)));
                    stack.push((ch[0], Some(ni)));
                }
            }
            TreeRef::Leaf(li) => {
                let Some(l) = leafs.get_mut(li) else { return Err(ModError::BadLeafIndex { index: li as i32, count: leafs.len() }) };
                l.parent = parent;
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- Mod_CalcPHS
/// Port of `Mod_CalcPHS`. Returns (avg visible, avg hearable). No-op when
/// there is no visdata (C requires world.loading && worldmodel && visdata).
pub fn calc_phs(model: &mut BrushModel) -> ModResult<(i64, i64)> {
    if model.visdata.is_empty() { return Ok((0, 0)); }
    let num = model.numleafs_usize();
    if num == 0 { return Ok((0, 0)); }
    let rowwords = (num + 31) >> 5;
    let rowbytes = rowwords * 4;

    let mut uncomp_vis = vec![0u8; rowbytes * num];
    let mut vcount: i64 = 0;
    for i in 0..num {
        let pvs = leaf_pvs(model, i);
        let row = &mut uncomp_vis[i * rowbytes..(i + 1) * rowbytes];
        row[..rowbytes.min(pvs.len())].copy_from_slice(&pvs[..rowbytes.min(pvs.len())]);
        if i == 0 { continue; }
        for j in 0..num {
            if row[j >> 3] & (1 << (j & 7)) != 0 { vcount += 1; }
        }
    }
    let mut uncomp_pas = vec![0u8; rowbytes * num];
    let mut compressed_pas: Vec<u8> = Vec::new();
    let mut visofs: Vec<usize> = Vec::with_capacity(num);
    let mut hcount: i64 = 0;
    for i in 0..num {
        let src_row: Vec<u8> = uncomp_vis[i * rowbytes..(i + 1) * rowbytes].to_vec();
        let dest = &mut uncomp_pas[i * rowbytes..(i + 1) * rowbytes];
        dest.copy_from_slice(&src_row);
        for j in 0..rowbytes {
            let bitbyte = src_row[j];
            if bitbyte == 0 { continue; }
            for k in 0..8 {
                if bitbyte & (1 << k) == 0 { continue; }
                let index = (j << 3) + k + 1;
                if index >= num { continue; }
                let src = &uncomp_vis[index * rowbytes..(index + 1) * rowbytes];
                for l in 0..rowbytes { dest[l] |= src[l]; }
            }
        }
        let comp = compress_vis(dest, num);
        visofs.push(compressed_pas.len());
        compressed_pas.extend_from_slice(&comp);
        if i == 0 { continue; }
        for j in 0..num {
            if dest[j >> 3] & (1 << (j & 7)) != 0 { hcount += 1; }
        }
    }
    model.pas_data = compressed_pas;
    for i in 0..num.min(model.leafs.len()) {
        model.leafs[i].compressed_pas_ofs = Some(visofs[i]);
    }
    Ok((vcount / num as i64, hcount / num as i64))
}

// ---------------------------------------------------------------- registry (Mod_FindName etc.)
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ModelSlot {
    pub name: String,
    pub needload: u32,
    pub loaded: Option<LoadedModel>,
}
#[derive(Debug, Default)]
pub struct ModelRegistry {
    pub slots: Vec<ModelSlot>,
    /// `com_models[handle]` indirection: index into slots.
    pub handles: Vec<Option<usize>>,
    pub load_sequence: u32,
}
impl ModelRegistry {
    pub fn new() -> Self { Self { slots: Vec::new(), handles: vec![None; MAX_MODELS], load_sequence: 0 } }

    /// `Mod_FindName`: strip leading '!', fix slashes, case-insensitive hit
    /// prolongs `needload`. Creates a free slot when `create`.
    pub fn find_name(&mut self, filename: &str, create: bool) -> Option<usize> {
        if filename.is_empty() { return None; }
        let name = filename.strip_prefix('!').unwrap_or(filename).replace('\\', "/");
        if name.is_empty() { return None; }
        for (i, s) in self.slots.iter().enumerate() {
            if !s.name.is_empty() && s.name.eq_ignore_ascii_case(&name) {
                self.slots[i].needload = self.load_sequence;
                return Some(i);
            }
        }
        if !create { return None; }
        // reuse a freed (empty-name) slot like C, else append (MAX_MODELS cap)
        if let Some(i) = self.slots.iter().position(|s| s.name.is_empty()) {
            self.slots[i].name = name;
            return Some(i);
        }
        if self.slots.len() >= MAX_MODELS { return None; }
        self.slots.push(ModelSlot { name, needload: self.load_sequence, loaded: None });
        Some(self.slots.len() - 1)
    }

    /// `Mod_Handle`.
    pub fn handle(&self, handle: i32) -> Option<usize> {
        if handle < 0 || handle as usize >= MAX_MODELS { return None; }
        self.handles.get(handle as usize).copied().flatten()
    }
    pub fn get_type(&self, handle: i32) -> ModType {
        self.handle(handle).and_then(|i| self.slots.get(i)).and_then(|s| s.loaded.as_ref()).map(|l| l.ty()).unwrap_or(ModType::Bad)
    }
    pub fn get_frames(&self, handle: i32) -> i32 {
        match self.handle(handle).and_then(|i| self.slots.get(i)).and_then(|s| s.loaded.as_ref()) {
            Some(l) => l.numframes(),
            None => 1,
        }
    }
    /// `Mod_GetBounds`: None for handle<=0 (C early-out) or unknown model.
    pub fn get_bounds(&self, handle: i32) -> Option<(Vec3, Vec3)> {
        if handle <= 0 { return None; }
        self.handle(handle).and_then(|i| self.slots.get(i)).and_then(|s| s.loaded.as_ref()).and_then(|l| l.bounds())
    }

    /// `Mod_LoadModel` dispatch (FS via `source`, GL via `loader`).
    pub fn load_model(
        &mut self,
        slot: usize,
        source: &dyn ByteSource,
        loader: &dyn TextureLoader,
        ctx: &LoadContext,
    ) -> ModResult<Option<()>> {
        let Some(s) = self.slots.get(slot) else { return Err(ModError::BadHandle(slot as i32)) };
        if s.loaded.is_some() || s.name.starts_with('*') { return Ok(Some(())); }
        let name = s.name.clone().replace('\\', "/");
        let buf = source.load(&name).map_err(|_| {
            // C clears the slot on FS failure
            ModError::FileNotFound(name.clone())
        })?;
        let magic = magic_of(&buf)?;
        let loaded = match classify_magic(magic) {
            ModType::Brush => LoadedModel::Brush(Box::new(load_brush_model(&buf, &name, ctx, loader, Some(source))?)),
            ModType::Studio | ModType::Sprite | ModType::Alias => LoadedModel::External { kind: classify_magic(magic), raw_len: buf.len() },
            ModType::Bad => {
                self.slots[slot] = ModelSlot::default();
                return Err(ModError::UnknownFormat { magic });
            }
        };
        self.slots[slot].needload = self.load_sequence;
        self.slots[slot].loaded = Some(loaded);
        Ok(Some(()))
    }

    /// `Mod_ForName` = FindName(create=true) + LoadModel.
    pub fn for_name(&mut self, name: &str, source: &dyn ByteSource, loader: &dyn TextureLoader, ctx: &LoadContext) -> ModResult<Option<usize>> {
        let Some(slot) = self.find_name(name, true) else { return Err(ModError::TooManyModels) };
        self.load_model(slot, source, loader, ctx)?;
        Ok(Some(slot))
    }

    /// `Mod_RegisterModel`.
    pub fn register_model(&mut self, name: &str, index: i32, source: &dyn ByteSource, loader: &dyn TextureLoader, ctx: &LoadContext) -> bool {
        if index < 0 || index as usize > MAX_MODELS { return false; }
        match self.for_name(name, source, loader, ctx) {
            Ok(Some(slot)) => {
                if (index as usize) < self.handles.len() { self.handles[index as usize] = Some(slot); }
                true
            }
            _ => false,
        }
    }

    /// `Mod_FreeUnused`.
    pub fn free_unused(&mut self) {
        let seq = self.load_sequence;
        for s in &mut self.slots {
            if !s.name.is_empty() && s.needload != seq {
                *s = ModelSlot::default();
            }
        }
    }
    /// `Mod_ClearAll`: keeps the player-model slot (handle MAX_MODELS-1).
    pub fn clear_all(&mut self, keep_playermodel: bool) {
        let plr = if keep_playermodel { self.handles.get(MAX_MODELS - 1).copied().flatten() } else { None };
        for (i, s) in self.slots.iter_mut().enumerate() {
            if Some(i) == plr { continue; }
            *s = ModelSlot::default();
        }
        if !keep_playermodel { self.slots.clear(); }
    }
    pub fn clear_user_data(&mut self) { /* client.dll hook absent in PASS 1 */ }
    /// `Mod_Modellist_f` core: (name, defaulted?) rows.
    pub fn modellist(&self) -> Vec<(String, bool)> {
        self.slots.iter().filter(|s| !s.name.is_empty()).map(|s| {
            let defaulted = matches!(&s.loaded, None) || matches!(&s.loaded, Some(LoadedModel::External { kind: ModType::Bad, .. }));
            (s.name.clone(), defaulted)
        }).collect()
    }
}

// ---------------------------------------------------------------- studio cache
/// `Mod_Calloc`/`Mod_LoadCacheFile`/`Mod_CacheCheck` pool analogue.
#[derive(Debug, Default, Clone)]
pub struct StudioCache { pub entries: Vec<Vec<u8>> }
impl StudioCache {
    pub fn calloc(&mut self, number: i32, size: usize) -> Option<usize> {
        if number <= 0 || size == 0 { return None; }
        self.entries.push(vec![0u8; number as usize * size]);
        Some(self.entries.len() - 1)
    }
    pub fn cache_check(&self, idx: usize) -> Option<&[u8]> { self.entries.get(idx).map(|v| &v[..]) }
    /// Name normalisation of Mod_LoadCacheFile: drop '!', '\\'->'/', lower.
    pub fn load_cache_file(&mut self, filename: &str, source: &dyn ByteSource) -> ModResult<usize> {
        let name: String = filename.chars().filter(|&c| c != '!').map(|c| if c == '\\' { '/' } else { c.to_ascii_lowercase() }).collect();
        if name.is_empty() { return Err(ModError::FileNotFound(filename.to_string())); }
        let buf = source.load(&name)?;
        self.entries.push(buf);
        Ok(self.entries.len() - 1)
    }
}

/// `Mod_Extradata`: only studio models carry extradata in C.
pub fn extradata(model: &LoadedModel) -> Option<&[u8]> {
    match model { LoadedModel::Brush(_) => None, LoadedModel::External { .. } => None }
}

/// One tessellated vertex: the `glvert_t` fields the C mesh builders fill
/// (position, tangent space, ST + lightmap coords, 0xFF-filled color).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TessVertex {
    pub vertex: Vec3,
    pub normal: Vec3,
    pub tangent: Vec3,
    pub binormal: Vec3,
    pub stcoord: [f32; 2],
    pub lmcoord: [f32; 2],
    pub color: [u8; 4],
}

/// A converted surface mesh (`msurfmesh_t` after `Mod_ConvertSurface`):
/// fan-triangulated soup, indices < 65536.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TessMesh {
    pub verts: Vec<TessVertex>,
    pub elems: Vec<u16>,
}

fn normalize_or_zero(v: Vec3) -> Vec3 {
    let len = vec_len3(v);
    if len > 0.0 && len.is_finite() { [v[0] / len, v[1] / len, v[2] / len] } else { [0.0; 3] }
}

/// Tangent space exactly as `Mod_BuildPolygon`/`Mod_SubdividePolygon`:
/// normal negated under SURF_PLANEBACK, tangent = texinfo vecs[0],
/// binormal = -vecs[1], all normalized.
fn tess_tangent_space(model: &BrushModel, surf: &MSurface) -> ModResult<(Vec3, Vec3, Vec3, usize)> {
    let plane = model.planes.get(surf.plane).ok_or(ModError::BadPlaneIndex { index: surf.plane as i32, count: model.planes.len() })?;
    let texinfo = model.texinfo.get(surf.texinfo).ok_or(ModError::BadTexinfoIndex { index: surf.texinfo as i32 })?;
    let mut normal = plane.normal;
    if surf.flags & SURF_PLANEBACK != 0 { normal = [-normal[0], -normal[1], -normal[2]]; }
    let binormal = [-texinfo.vecs[1][0], -texinfo.vecs[1][1], -texinfo.vecs[1][2]];
    Ok((normalize_or_zero(normal), normalize_or_zero([texinfo.vecs[0][0], texinfo.vecs[0][1], texinfo.vecs[0][2]]), normalize_or_zero(binormal), texinfo.texture))
}

/// ST + LM coords for one vertex, C formulas. This port's `MSurface` has
/// no `light_s/light_t`, so the lightmap block origin is 0 (deviation
/// noted in SUMMARY); lm sample size / block size come from the world.
fn tess_st_lm(model: &BrushModel, surf: &MSurface, texinfo: &MTexInfo, tex_w: f32, tex_h: f32, lightmap: bool, tess_scale: f32, v: Vec3) -> ([f32; 2], [f32; 2]) {
    let d0 = dot3(v, [texinfo.vecs[0][0], texinfo.vecs[0][1], texinfo.vecs[0][2]]) + texinfo.vecs[0][3];
    let d1 = dot3(v, [texinfo.vecs[1][0], texinfo.vecs[1][1], texinfo.vecs[1][2]]) + texinfo.vecs[1][3];
    let st = if lightmap {
        [if tex_w > 0.0 { d0 / tex_w } else { 0.0 }, if tex_h > 0.0 { d1 / tex_h } else { 0.0 }]
    } else {
        // SURF_DRAWTILED branch of Mod_SubdividePolygon: dot * (1/tessSize)
        [(d0 - texinfo.vecs[0][3]) * tess_scale, (d1 - texinfo.vecs[1][3]) * tess_scale]
    };
    let lm = if lightmap {
        let sample = if model.world.lm_sample_size > 0 { model.world.lm_sample_size as f32 } else { LM_SAMPLE_SIZE_DEFAULT as f32 };
        let block = if model.world.block_size > 0 { model.world.block_size as f32 } else { BLOCK_SIZE_DEFAULT as f32 };
        let denom = block * sample;
        [
            (d0 - surf.texturemins[0] as f32 + (sample as i32 >> 1) as f32) / denom,
            (d1 - surf.texturemins[1] as f32 + (sample as i32 >> 1) as f32) / denom,
        ]
    } else { [0.0, 0.0] };
    (st, lm)
}

fn tess_vertex(model: &BrushModel, surf: &MSurface, texinfo: &MTexInfo, normal: Vec3, tangent: Vec3, binormal: Vec3, lightmap: bool, tess_scale: f32, v: Vec3) -> TessVertex {
    let (w, h) = model.textures.get(texinfo.texture).map(|t| (t.width as f32, t.height as f32)).unwrap_or((0.0, 0.0));
    let (st, lm) = tess_st_lm(model, surf, texinfo, w, h, lightmap, tess_scale, v);
    TessVertex { vertex: v, normal, tangent, binormal, stcoord: st, lmcoord: lm, color: [0xFF; 4] }
}

/// Surface polygon positions from `surfedges`/`edges`, the loop shared by
/// `Mod_BuildSurfacePolygons` and `Mod_TesselatePolygon` (positive edge →
/// `v[0]`, negative → `v[1]` of the negated edge). Index errors become
/// `ModError` instead of C's OOB read; polygons are capped at
/// `MAX_SIDE_VERTS` like C (further edges are dropped, not fatal).
pub fn surface_polygon_verts(model: &BrushModel, surf: &MSurface) -> ModResult<Vec<Vec3>> {
    if surf.firstedge < 0 || surf.numedges < 0 { return Err(ModError::BadEdge { index: surf.firstedge }); }
    let mut out = Vec::new();
    for i in 0..surf.numedges as usize {
        if i >= MAX_SIDE_VERTS { break; }
        let e = *model.surfedges.get(surf.firstedge as usize + i)
            .ok_or(ModError::BadEdge { index: surf.firstedge + i as i32 })?;
        let edge = model.edges.get(e.unsigned_abs() as usize).ok_or(ModError::BadEdge { index: e })?;
        let vi = if e > 0 { edge.v[0] } else if e < 0 { edge.v[1] } else { return Err(ModError::BadEdge { index: 0 }) };
        let v = model.vertexes.get(vi as usize).ok_or(ModError::BadEdge { index: vi as i32 })?;
        out.push(v.position);
    }
    Ok(out)
}

/// `Mod_BuildPolygon`: one fan mesh (0, i+1, i+2) over the polygon verts.
pub fn build_polygon_mesh(model: &BrushModel, surf: &MSurface, verts: &[Vec3]) -> ModResult<TessMesh> {
    if verts.len() < 3 { return Ok(TessMesh::default()); }
    let (normal, tangent, binormal, _) = tess_tangent_space(model, surf)?;
    let texinfo = &model.texinfo[surf.texinfo];
    let mut mesh = TessMesh { verts: Vec::with_capacity(verts.len()), elems: Vec::with_capacity((verts.len() - 2) * 3) };
    for &v in verts { mesh.verts.push(tess_vertex(model, surf, texinfo, normal, tangent, binormal, true, 0.0, v)); }
    for i in 0..verts.len() - 2 { mesh.elems.extend_from_slice(&[0, (i + 1) as u16, (i + 2) as u16]); }
    Ok(mesh)
}

/// Recursive plane-cut subdivision (`Mod_SubdividePolygon`): each axis is
/// cut at the tessSize-snapped midpoint while both sides keep >= 8 units;
/// intersection points are lerped. Leaf pieces become centre-fan meshes
/// (average vertex + polygon verts + first vert copied last) — the piece
/// format `Mod_ConvertSurface` fan-triangulates. Non-finite / non-positive
/// tess sizes fall back to the C water default 64.0.
pub fn subdivide_polygon(model: &BrushModel, surf: &MSurface, verts: &[Vec3], tess_size: f32) -> ModResult<TessMesh> {
    let tess = if tess_size.is_finite() && tess_size > 0.0 { tess_size } else { 64.0 };
    // pieces: (verts, is_subdivided-format) collected first, converted after
    let mut pieces: Vec<Vec<Vec3>> = Vec::new();
    fn cut(verts: &[Vec3], tess: f32, out: &mut Vec<Vec<Vec3>>) {
        if verts.len() < 3 { return; }
        let mut mins = [f32::INFINITY; 3];
        let mut maxs = [f32::NEG_INFINITY; 3];
        for v in verts { for i in 0..3 { mins[i] = mins[i].min(v[i]); maxs[i] = maxs[i].max(v[i]); } }
        for axis in 0..3 {
            let m = tess * (((mins[axis] + maxs[axis]) * 0.5) / tess + 0.5).floor();
            if maxs[axis] - m < 8.0 || m - mins[axis] < 8.0 { continue; }
            let n = verts.len();
            let dist: Vec<f32> = verts.iter().map(|v| v[axis] - m).collect();
            if dist.iter().all(|&d| d >= 0.0) || dist.iter().all(|&d| d <= 0.0) { continue; }
            let (mut front, mut back) = (Vec::new(), Vec::new());
            for j in 0..n {
                let (a, b) = (verts[j], verts[(j + 1) % n]);
                let (da, db) = (dist[j], dist[(j + 1) % n]);
                if da >= 0.0 { front.push(a); }
                if da <= 0.0 { back.push(a); }
                if da == 0.0 || db == 0.0 { continue; }
                if (da > 0.0) != (db > 0.0) {
                    let t = da / (da - db);
                    let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
                    front.push(p);
                    back.push(p);
                }
            }
            cut(&front, tess, out);
            cut(&back, tess, out);
            return;
        }
        out.push(verts.to_vec());
    }
    cut(verts, tess, &mut pieces);
    // Mod_ConvertSurface: concat pieces with a u16 base offset per piece.
    let (normal, tangent, binormal, _) = tess_tangent_space(model, surf)?;
    let texinfo = &model.texinfo[surf.texinfo];
    let lightmap = surf.flags & SURF_DRAWTILED == 0;
    let scale = 1.0 / tess;
    let mut mesh = TessMesh::default();
    for piece in &pieces {
        if piece.len() < 3 { continue; }
        let base = mesh.verts.len();
        if base + piece.len() + 2 > 0x1_0000 { return Err(ModError::BadEdge { index: base as i32 }); }
        let mut vs: Vec<TessVertex> = piece.iter().map(|&v| tess_vertex(model, surf, texinfo, normal, tangent, binormal, lightmap, scale, v)).collect();
        // centre vertex: averages, renormalized tangent space (C formulas)
        let inv = 1.0 / vs.len() as f32;
        let avg = |sel: fn(&TessVertex) -> Vec3| { let mut s = [0.0f32; 3]; for v in &vs { let x = sel(v); s = [s[0] + x[0], s[1] + x[1], s[2] + x[2]]; } [s[0] * inv, s[1] * inv, s[2] * inv] };
        let (st, lm) = {
            let mut s = [0.0f32; 2]; let mut l = [0.0f32; 2];
            for v in &vs { s = [s[0] + v.stcoord[0], s[1] + v.stcoord[1]]; l = [l[0] + v.lmcoord[0], l[1] + v.lmcoord[1]]; }
            ([s[0] * inv, s[1] * inv], [l[0] * inv, l[1] * inv])
        };
        let centre = TessVertex {
            vertex: avg(|v| v.vertex),
            normal: normalize_or_zero(avg(|v| v.normal)),
            tangent: normalize_or_zero(avg(|v| v.tangent)),
            binormal: normalize_or_zero(avg(|v| v.binormal)),
            stcoord: st, lmcoord: lm, color: [0xFF; 4],
        };
        let first = vs[0];
        mesh.verts.push(centre);
        mesh.verts.append(&mut vs);
        mesh.verts.push(first); // C copies verts[1] to the last slot
        // fan: (centre, i, i+1) for i in piece verts + closing wrap
        let total = piece.len() + 2;
        for i in 0..total - 2 {
            mesh.elems.extend_from_slice(&[base as u16, (base + i + 1) as u16, (base + i + 2) as u16]);
        }
    }
    Ok(mesh)
}

/// `Mod_BuildSurfacePolygons` branch: water-turbulent (non-reflect) and
/// sky-sphere surfaces subdivide at 64.0, everything else is one polygon.
pub fn build_surface_polygons(model: &BrushModel, surf_idx: usize) -> ModResult<TessMesh> {
    let surf = model.surfaces.get(surf_idx).ok_or(ModError::BadEdge { index: surf_idx as i32 })?;
    let verts = surface_polygon_verts(model, surf)?;
    // C also gates the sky branch on `world.loading`; this port's WorldInfo
    // has no such field (it lives on LoadContext at load time), and
    // `sky_sphere` is only set by the sky-material pass, so the flag alone
    // is the faithful available condition here.
    let subdivide = (surf.flags & SURF_DRAWTURB != 0 && surf.flags & SURF_REFLECT == 0)
        || (surf.flags & SURF_DRAWSKY != 0 && model.world.sky_sphere);
    if subdivide { subdivide_polygon(model, surf, &verts, 64.0) } else { build_polygon_mesh(model, surf, &verts) }
}

/// `Mod_TesselatePolygon`: re-tessellate one surface of `model` at
/// `tess_size` (C bounds it to [8, 256]) and return the converted mesh.
pub fn tessellate_polygon(model: &BrushModel, surf_idx: usize, tess_size: f32) -> ModResult<TessMesh> {
    let surf = model.surfaces.get(surf_idx).ok_or(ModError::BadEdge { index: surf_idx as i32 })?;
    let verts = surface_polygon_verts(model, surf)?;
    let tess = if tess_size.is_finite() { tess_size.clamp(8.0, 256.0) } else { 64.0 };
    subdivide_polygon(model, surf, &verts, tess)
}

impl BrushModel {
    /// Method form of [`build_surface_polygons`].
    pub fn build_surface_polygons(&self, surf_idx: usize) -> ModResult<TessMesh> { build_surface_polygons(self, surf_idx) }
    /// Method form of [`tessellate_polygon`].
    pub fn tessellate_polygon(&self, surf_idx: usize, tess_size: f32) -> ModResult<TessMesh> { tessellate_polygon(self, surf_idx, tess_size) }
}

/// Compat shim (signature preserved from PASS 1): C's `Mod_TesselatePolygon`
/// needs `(surf, mod, tessSize)` — there is no model-free form, so this
/// no-arg entry intentionally does nothing. Real tessellation is
/// [`tessellate_polygon`] / [`BrushModel::tessellate_polygon`].
pub fn mod_tesselate_polygon() {}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- hand-built BSP builder -------------------------------------------
    struct LumpSpec { ofs: i32, len: i32 }
    fn build_bsp(version: i32, visleafs: i32) -> Vec<u8> {
        // lump payloads in C load order
        let entities: Vec<u8> = b"{ \"wad\" \"a.wad;b.wad\" \"mapversion\" \"220\" \"message\" \"hi\" }\0".to_vec();
        let mut planes = Vec::new();
        planes.extend_from_slice(&1.0f32.to_le_bytes());
        planes.extend_from_slice(&0.0f32.to_le_bytes());
        planes.extend_from_slice(&0.0f32.to_le_bytes());
        planes.extend_from_slice(&0.0f32.to_le_bytes()); // dist
        planes.extend_from_slice(&0i32.to_le_bytes()); // type X
        // textures lump: num=3 (+0anim/+1anim sequencing targets), dataofs[0..3]
        let mut tex = Vec::new();
        tex.extend_from_slice(&3i32.to_le_bytes());
        let mip_off = 4 + 3 * 4;
        let mk_mip = |name: &str, w: u32, h: u32| -> Vec<u8> {
            let mut m = Vec::new();
            let mut nm = [0u8; 16];
            nm[..name.len()].copy_from_slice(name.as_bytes());
            m.extend_from_slice(&nm);
            m.extend_from_slice(&w.to_le_bytes());
            m.extend_from_slice(&h.to_le_bytes());
            m.extend_from_slice(&40u32.to_le_bytes());
            for _ in 0..3 { m.extend_from_slice(&0u32.to_le_bytes()); }
            m.extend(std::iter::repeat(0x7f).take(64));
            m
        };
        let mips = [mk_mip("brick", 16, 16), mk_mip("+0wall", 16, 16), mk_mip("+1wall", 16, 16)];
        let mut offs = Vec::new();
        let mut acc = mip_off as i32;
        for m in &mips { offs.push(acc); acc += m.len() as i32; }
        for o in &offs { tex.extend_from_slice(&o.to_le_bytes()); }
        for m in &mips { tex.extend_from_slice(m); }
        // vertexes: triangle in z=0 plane
        let mut verts = Vec::new();
        for v in [[0.0f32, 0.0, 0.0], [16.0, 0.0, 0.0], [0.0, 16.0, 0.0]] {
            for x in v { verts.extend_from_slice(&x.to_le_bytes()); }
        }
        // edges: 0 unused, 1:(0,1) 2:(1,2) 3:(2,0)
        let mut edges = Vec::new();
        for e in [[0u16, 0u16], [0, 1], [1, 2], [2, 0]] { for x in e { edges.extend_from_slice(&x.to_le_bytes()); } }
        let mut surfedges = Vec::new();
        for e in [1i32, 2, 3] { surfedges.extend_from_slice(&e.to_le_bytes()); }
        let lighting: Vec<u8> = vec![128, 64, 32];
        let visibility: Vec<u8> = vec![0b10]; // leaf1 visible bit1
        // texinfo: s=(1,0,0,0) t=(0,1,0,0) miptex0 flags0
        let mut texinfo = Vec::new();
        for v in [[1.0f32, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]] { for x in v { texinfo.extend_from_slice(&x.to_le_bytes()); } }
        texinfo.extend_from_slice(&0i32.to_le_bytes());
        texinfo.extend_from_slice(&0i32.to_le_bytes());
        // face: planenum0 side0 firstedge0 numedges3 texinfo0 styles lightofs0
        let mut faces = Vec::new();
        faces.extend_from_slice(&0u16.to_le_bytes());
        faces.extend_from_slice(&0i16.to_le_bytes());
        faces.extend_from_slice(&0i32.to_le_bytes());
        faces.extend_from_slice(&3i16.to_le_bytes());
        faces.extend_from_slice(&0i16.to_le_bytes());
        faces.extend_from_slice(&[0u8, 255, 255, 255]);
        faces.extend_from_slice(&0i32.to_le_bytes());
        let marks: Vec<u8> = 0u16.to_le_bytes().to_vec();
        // leafs: 0 solid, 1 empty visofs0 marksurf0..1 ambient 10,20,30,40
        let mut leafs = Vec::new();
        let mk_leaf = |contents: i32, visofs: i32, firstmark: u16, nummark: u16, amb: [u8; 4]| {
            let mut l = Vec::new();
            l.extend_from_slice(&contents.to_le_bytes());
            l.extend_from_slice(&visofs.to_le_bytes());
            for x in [-16i16, -16, 0] { l.extend_from_slice(&x.to_le_bytes()); }
            for x in [16i16, 16, 16] { l.extend_from_slice(&x.to_le_bytes()); }
            l.extend_from_slice(&firstmark.to_le_bytes());
            l.extend_from_slice(&nummark.to_le_bytes());
            l.extend_from_slice(&amb);
            l
        };
        leafs.extend(mk_leaf(CONTENTS_SOLID, -1, 0, 0, [0; 4]));
        leafs.extend(mk_leaf(CONTENTS_EMPTY, 0, 0, 1, [10, 20, 30, 40]));
        // node: plane0 children[leaf1=-2, leaf0=-1]
        let mut nodes = Vec::new();
        nodes.extend_from_slice(&0i32.to_le_bytes());
        nodes.extend_from_slice(&(-2i16).to_le_bytes());
        nodes.extend_from_slice(&(-1i16).to_le_bytes());
        for x in [-16i16, -16, 0] { nodes.extend_from_slice(&x.to_le_bytes()); }
        for x in [16i16, 16, 16] { nodes.extend_from_slice(&x.to_le_bytes()); }
        nodes.extend_from_slice(&0u16.to_le_bytes());
        nodes.extend_from_slice(&1u16.to_le_bytes());
        // clipnode: plane0 children[-2,-1]
        let mut clip = Vec::new();
        clip.extend_from_slice(&0i32.to_le_bytes());
        clip.extend_from_slice(&(-2i16).to_le_bytes());
        clip.extend_from_slice(&(-1i16).to_le_bytes());
        // submodel: mins/maxes/origin, headnodes 0, visleafs, firstface0 numfaces1
        let mut models = Vec::new();
        for v in [[-16.0f32, -16.0, 0.0], [16.0, 16.0, 0.0], [0.0, 0.0, 0.0]] { for x in v { models.extend_from_slice(&x.to_le_bytes()); } }
        for _ in 0..4 { models.extend_from_slice(&0i32.to_le_bytes()); }
        models.extend_from_slice(&visleafs.to_le_bytes());
        models.extend_from_slice(&0i32.to_le_bytes());
        models.extend_from_slice(&1i32.to_le_bytes());
        assert_eq!(models.len(), DMODEL_SIZE);

        let payloads: Vec<&[u8]> = vec![&entities, &planes, &tex, &verts, &visibility, &nodes, &texinfo, &faces, &lighting, &clip, &leafs, &marks, &edges, &surfedges, &models];
        let n_lumps = if version == XTBSP_VERSION {
            // pad clip2/clip3 empty
            17
        } else { 15 };
        let hdr_size = 4 + n_lumps * 8;
        let mut out = vec![0u8; hdr_size];
        out[0..4].copy_from_slice(&version.to_le_bytes());
        let mut specs = Vec::new();
        let mut ofs = hdr_size as i32;
        for (i, p) in payloads.iter().enumerate() {
            specs.push(LumpSpec { ofs, len: p.len() as i32 });
            let _ = i;
            ofs += p.len() as i32;
        }
        while specs.len() < n_lumps { specs.push(LumpSpec { ofs, len: 0 }); }
        for (i, s) in specs.iter().enumerate() {
            out[4 + i * 8..4 + i * 8 + 4].copy_from_slice(&s.ofs.to_le_bytes());
            out[4 + i * 8 + 4..4 + i * 8 + 8].copy_from_slice(&s.len.to_le_bytes());
        }
        for p in &payloads { out.extend_from_slice(p); }
        out
    }

    fn load_hand() -> BrushModel {
        let buf = build_bsp(HLBSP_VERSION, 1);
        let ctx = LoadContext::for_world();
        load_brush_model(&buf, "maps/test.bsp", &ctx, &NoTextureLoader, None).expect("hand BSP loads")
    }

    #[test]
    fn disk_sizes_match_c() {
        assert_eq!(DHEADER_SIZE, 124);
        assert_eq!(DHEADER31_SIZE, 140);
        assert_eq!(DMODEL_SIZE, 64);
        assert_eq!(DNODE_SIZE, 24);
        assert_eq!(DLEAF_SIZE, 28);
        assert_eq!(DFACE_SIZE, 20);
        assert_eq!(MIP_T_SIZE, 40);
    }

    #[test]
    fn hand_bsp_core_parsers() {
        let m = load_hand();
        assert_eq!(m.version, HLBSP_VERSION);
        // alpha rule fired: entities claim mapversion 220 + RGB lighting
        assert_eq!(m.world.mapversion, 220);
        assert_eq!(m.planes.len(), 1);
        assert_eq!(m.planes[0].normal, [1.0, 0.0, 0.0]);
        assert_eq!(m.planes[0].signbits, 0);
        assert_eq!(m.vertexes.len(), 3);
        assert_eq!(m.edges.len(), 4);
        assert_eq!(m.surfedges, vec![1, 2, 3]);
        assert_eq!(m.textures.len(), 3);
        assert_eq!(m.textures[0].name, "brick");
        // anim sequencing: +0wall -> +1wall -> +0wall
        assert_eq!(m.textures[1].anim_next, Some(2));
        assert_eq!(m.textures[2].anim_next, Some(1));
        assert_eq!(m.textures[1].anim_total, 2 * ANIM_CYCLE);
        assert_eq!(m.textures[2].anim_min, ANIM_CYCLE);
        assert_eq!(m.texinfo[0].mipadjust, 1.0);
        assert_eq!(m.surfaces.len(), 1);
        assert_eq!(m.surfaces[0].plane, 0);
        assert_eq!(m.surfaces[0].numedges, 3);
        assert_eq!(m.surfaces[0].light_sample_ofs, Some(0));
        assert_eq!(m.lightdata, vec![Color24 { r: 128, g: 64, b: 32 }]);
        assert_eq!(m.leafs.len(), 2);
        assert_eq!(m.leafs[0].contents, CONTENTS_SOLID);
        assert_eq!(m.leafs[1].contents, CONTENTS_EMPTY);
        assert_eq!(m.leafs[1].ambient_sound_level, [10, 20, 30, 40]);
        assert_eq!(m.leafs[1].compressed_vis_ofs, Some(0));
        assert!(matches!(m.nodes[0].children, [TreeRef::Leaf(1), TreeRef::Leaf(0)]));
        assert_eq!(m.leafs[1].parent, Some(0));
        // submodel mins spread by a pixel
        assert_eq!(m.submodels[0].mins, [-17.0, -17.0, -1.0]);
        assert_eq!(m.submodels[0].maxs, [17.0, 17.0, 1.0]);
        assert_eq!(m.numleafs, 1);
        assert_eq!(m.wadlist, vec!["a".to_string(), "b".to_string()]);
        assert_eq!(m.world.message, "hi");
        // hull0 built from nodes; hulls1..3 share clipnodes
        assert_eq!(m.hulls[0].clipnodes.len(), 1);
        assert_eq!(m.hulls[0].clipnodes[0].children, [-1, -2]); // leaf contents
        assert_eq!(m.hulls[1].clipnodes.len(), 1);
        assert_eq!(m.hulls[1].clipnodes[0].children, [-2, -1]);
        assert_eq!(m.numclipnodes, 1);
        assert_eq!(m.numframes, 2);
    }

    #[test]
    fn point_contents_and_leafnum() {
        let m = load_hand();
        // plane x=0: diff<=0 -> children[1] = leaf0 (SOLID)
        assert_eq!(mod_leaf_point_contents(&m, [-5.0, 0.0, 0.0]).unwrap(), CONTENTS_SOLID);
        assert_eq!(mod_leaf_point_contents(&m, [5.0, 0.0, 0.0]).unwrap(), CONTENTS_EMPTY);
        assert_eq!(point_leafnum(Some(&m), [5.0, 0.0, 0.0]), 1);
        assert_eq!(point_leafnum(Some(&m), [-5.0, 0.0, 0.0]), 0);
        assert_eq!(point_leafnum(None, [0.0; 3]), 0);
        assert_eq!(ambient_levels(&m, [5.0, 0.0, 0.0]), [10, 20, 30, 40]);
        // PVS for leaf1: visdata byte 0b10, row = (1+7)>>3 = 1
        assert_eq!(m.leaf_pvs(1), vec![0b10]);
        assert_eq!(m.leaf_pvs(0), vec![0xFF]);
    }

    #[test]
    fn box_leafnums_and_visible() {
        let m = load_hand();
        let ll = box_leafnums(&m, [-16.0, -16.0, -16.0], [16.0, 16.0, 16.0], 256);
        assert_eq!(ll.list, vec![0, -1]); // leaf1 -> 0, leaf0 -> -1
        assert_eq!(ll.topnode, 0);
        assert!(!ll.overflowed);
        // leafnum 0 with bit0 set -> visible; no bits -> not visible
        assert!(box_visible(&m, [-16.0, -16.0, -16.0], [16.0, 16.0, 16.0], Some(&[0b01])));
        assert!(!box_visible(&m, [-16.0, -16.0, -16.0], [16.0, 16.0, 16.0], Some(&[0b00])));
        assert!(box_visible(&m, [1.0, 0.0, 0.0], [2.0, 1.0, 1.0], Some(&[0b01])));
        assert!(box_visible(&m, [1.0, 0.0, 0.0], [2.0, 1.0, 1.0], None));
        // overflow at listsize 1
        let ll2 = box_leafnums(&m, [-16.0; 3], [16.0; 3], 1);
        assert!(ll2.overflowed);
    }

    #[test]
    fn vis_compress_roundtrip() {
        // numleafs=16 -> row 2 bytes: [0x0F, 0x00] compresses run
        let row = vec![0x0Fu8, 0x00];
        let enc = compress_vis(&row, 16);
        assert_eq!(enc, vec![0x0F, 0x00, 1]);
        assert_eq!(decompress_vis(Some(&enc), 16), row);
        assert_eq!(decompress_vis(None, 16), vec![0xFF, 0xFF]);
        // long zero run caps at 255 per run byte
        let zeros = vec![0u8; 40];
        let enc2 = compress_vis(&zeros, 40 * 8);
        assert_eq!(decompress_vis(Some(&enc2), 40 * 8), zeros);
    }

    #[test]
    fn header_dispatch_and_errors() {
        assert_eq!(classify_magic(IDSTUDIOHEADER), ModType::Studio);
        assert_eq!(classify_magic(IDSPRITEHEADER), ModType::Sprite);
        assert_eq!(classify_magic(IDALIASHEADER), ModType::Alias);
        assert_eq!(classify_magic(30), ModType::Brush);
        assert_eq!(classify_magic(31), ModType::Brush);
        assert_eq!(classify_magic(999), ModType::Bad);
        // bad version rejected by brush loader
        let mut buf = build_bsp(99, 1);
        let ctx = LoadContext::for_world();
        // header version field is what parse sees; builders wrote 99.. lumps still 15
        buf[0..4].copy_from_slice(&99i32.to_le_bytes());
        assert!(matches!(load_brush_model(&buf, "x.bsp", &ctx, &NoTextureLoader, None), Err(ModError::BadVersion { found: 99, .. })));
        // truncated
        assert!(load_brush_model(&[1, 2], "x.bsp", &ctx, &NoTextureLoader, None).is_err());
    }

    #[test]
    fn v31_header_parses() {
        let buf = build_bsp(XTBSP_VERSION, 1);
        let ctx = LoadContext::for_world();
        let m = load_brush_model(&buf, "maps/v31.bsp", &ctx, &NoTextureLoader, None).expect("v31 loads");
        assert_eq!(m.version, XTBSP_VERSION);
        assert_eq!(m.world.lm_sample_size, 8);
        assert_eq!(m.numclipnodes, 1); // clip2/clip3 empty
        assert_eq!(m.hulls[2].clipnodes.len(), 0);
    }

    #[test]
    fn calc_phs_runs_on_hand_model() {
        let mut m = load_hand();
        // numleafs(effective)=1: trivial PHS
        let (v, h) = calc_phs(&mut m).unwrap();
        assert_eq!((v, h), (0, 0));
        assert!(m.leafs[0].compressed_pas_ofs.is_some());
        // with visleafs=2 builder variant, pas has an entry for leaf1 too
        let buf = build_bsp(HLBSP_VERSION, 2);
        let ctx = LoadContext::for_world();
        let mut m2 = load_brush_model(&buf, "maps/t.bsp", &ctx, &NoTextureLoader, None).unwrap();
        let (_, _) = calc_phs(&mut m2).unwrap();
        assert!(m2.leafs[1].compressed_pas_ofs.is_some());
        assert!(!m2.pas_data.is_empty());
    }

    #[test]
    fn surface_flags_rules() {
        let (f, r) = surface_flags_for_texture("sky1", 0, false, false);
        assert!(f & SURF_DRAWSKY != 0 && f & SURF_DRAWTILED != 0 && !r);
        let (f, _) = surface_flags_for_texture("*water", 0, false, false);
        assert!(f & SURF_DRAWTURB != 0);
        let (f, _) = surface_flags_for_texture("water", 0, false, false);
        assert!(f & SURF_NOCULL != 0 && f & SURF_DRAWTURB != 0);
        let (f, r) = surface_flags_for_texture("!reflect", 0, false, false);
        assert!(f & SURF_REFLECT != 0 && r);
        let (f, _) = surface_flags_for_texture("{glass", 0, false, false);
        assert!(f & SURF_TRANSPARENT != 0);
        let (f, _) = surface_flags_for_texture("scroll1", TEX_SPECIAL, false, false);
        assert!(f & SURF_CONVEYOR != 0 && f & SURF_DRAWTILED != 0);
        let (f, _) = surface_flags_for_texture("*default", 0, false, false);
        assert_eq!(f, 0);
    }

    #[test]
    fn registry_find_and_dispatch() {
        let mut reg = ModelRegistry::new();
        let bsp = build_bsp(HLBSP_VERSION, 1);
        let src = MemSource { files: vec![("maps/test.bsp".to_string(), bsp), ("m.mdl".to_string(), IDSTUDIOHEADER.to_le_bytes().to_vec())] };
        let ctx = LoadContext::for_world();
        let slot = reg.for_name("maps/test.bsp", &src, &NoTextureLoader, &ctx).unwrap().unwrap();
        assert_eq!(reg.get_type(0), ModType::Bad); // handles not registered yet
        assert!(reg.register_model("maps/test.bsp", 1, &src, &NoTextureLoader, &ctx));
        assert_eq!(reg.get_type(1), ModType::Brush);
        assert_eq!(reg.get_frames(1), 2);
        assert!(reg.get_bounds(1).is_some());
        assert!(reg.get_bounds(0).is_none());
        let slot2 = reg.for_name("maps/test.bsp", &src, &NoTextureLoader, &ctx).unwrap().unwrap();
        assert_eq!(slot, slot2);
        // studio dispatch -> External stub
        reg.for_name("m.mdl", &src, &NoTextureLoader, &ctx).unwrap();
        assert!(reg.modellist().iter().any(|(n, _)| n == "m.mdl"));
        // missing file: find creates, load errors, slot cleared
        let miss = reg.find_name("nope.bsp", true).unwrap();
        assert!(reg.load_model(miss, &src, &NoTextureLoader, &ctx).is_err());
        assert_eq!(reg.find_name("nope.bsp", false), Some(miss));
        // fix slashes + leading '!'
        assert!(reg.find_name("!maps\\test.bsp", false).is_some());
    }

    #[test]
    fn entities_and_origin_parse() {
        let info = parse_entities_info(b"{ \"wad\" \"x.wad;y.wad\" \"mapversion\" \"220\" }\n{ \"model\" \"*1\" \"origin\" \"1 2 3\" }").unwrap();
        assert_eq!(info.wadlist, vec!["x".to_string(), "y".to_string()]);
        assert_eq!(info.mapversion, Some(220));
        let org = find_model_origin(b"{ \"model\" \"*1\" \"origin\" \"1 2 3\" }", "*1").unwrap();
        assert_eq!(org, [1.0, 2.0, 3.0]);
        assert!(parse_entities_info(b"nonsense").is_err());
    }

    #[test]
    fn usage_and_sizes_accounting() {
        let (pct, lvl) = usage_level(100, 100);
        assert!(pct > 99.9 && lvl == UsageLevel::Overflow);
        assert_eq!(array_usage(3, 10, 4), 12);
        let m = load_hand();
        let (rows, total) = bsp_file_sizes(&m);
        assert!(total > 0);
        assert!(rows.iter().any(|r| r.name == "faces" && r.bytes == DFACE_SIZE as i64));
        let (mins, maxs) = setup_hulls();
        assert_eq!(mins, CM_HULLMINS);
        assert_eq!(maxs[0], [16.0, 16.0, 36.0]);
    }

    #[test]
    fn studio_cache_pool() {
        let mut cache = StudioCache::default();
        let a = cache.calloc(4, 8).unwrap();
        assert_eq!(cache.cache_check(a).unwrap().len(), 32);
        assert!(cache.calloc(0, 8).is_none());
        let src = MemSource { files: vec![("models/x.mdl".to_string(), vec![9, 9, 9])] };
        let b = cache.load_cache_file("!MODELS\\X.MDL", &src).unwrap();
        assert_eq!(cache.cache_check(b).unwrap(), &[9, 9, 9]);
    }

    // ---- REALIZATION: miptex decode + GL upload via recording backend ----
    fn mk_mip_raw(name: &str, w: u32, h: u32, pixels: &[u8], palette: Option<&[u8; 768]>) -> Vec<u8> {
        let mut m = Vec::new();
        let mut nm = [0u8; 16];
        nm[..name.len()].copy_from_slice(name.as_bytes());
        m.extend_from_slice(&nm);
        m.extend_from_slice(&w.to_le_bytes());
        m.extend_from_slice(&h.to_le_bytes());
        m.extend_from_slice(&40u32.to_le_bytes());
        for _ in 0..3 { m.extend_from_slice(&0u32.to_le_bytes()); }
        m.extend_from_slice(pixels);
        let total_mips = ((w as usize * h as usize) * 85) >> 6;
        let have = m.len() - 40;
        if total_mips > have { m.extend(std::iter::repeat(0u8).take(total_mips - have)); }
        if let Some(p) = palette {
            m.extend_from_slice(&256u16.to_le_bytes());
            m.extend_from_slice(p);
        }
        m
    }

    #[test]
    fn decode_miptex_grayscale_and_transparent() {
        let raw = mk_mip_raw("brick", 2, 2, &[0, 1, 255, 16], None);
        let (w, h, rgba) = decode_miptex_rgba("brick", &raw).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(rgba, vec![0, 0, 0, 255, 1, 1, 1, 255, 255, 255, 255, 255, 16, 16, 16, 255]);
        // '{' textures: index 255 -> alpha 0
        let (_, _, rgba_t) = decode_miptex_rgba("{glass", &raw).unwrap();
        assert_eq!(rgba_t[8..12], [255, 255, 255, 0]);
        // malformed inputs decode to None, never panic
        assert!(decode_miptex_rgba("x", &[]).is_none());
        assert!(decode_miptex_rgba("x", &[0u8; 40]).is_none()); // zero size
        let mut zero_ofs = mk_mip_raw("x", 2, 2, &[1, 2, 3, 4], None);
        zero_ofs[24..28].copy_from_slice(&0u32.to_le_bytes());
        assert!(decode_miptex_rgba("x", &zero_ofs).is_none());
        let mut trunc = mk_mip_raw("x", 64, 64, &[1, 2], None);
        trunc.truncate(50); // header claims 64x64, payload cut short
        assert!(decode_miptex_rgba("x", &trunc).is_none());
    }

    #[test]
    fn decode_miptex_custom_palette() {
        let mut pal = [0u8; 768];
        pal[3..6].copy_from_slice(&[10, 20, 30]); // index 1
        pal[6..9].copy_from_slice(&[200, 100, 50]); // index 2
        let raw = mk_mip_raw("hltex", 2, 1, &[2, 1], Some(&pal));
        let (w, h, rgba) = decode_miptex_rgba("hltex", &raw).unwrap();
        assert_eq!((w, h), (2, 1));
        assert_eq!(rgba, vec![200, 100, 50, 255, 10, 20, 30, 255]);
    }

    #[test]
    fn upload_miptex_via_recording_and_null() {
        let raw = mk_mip_raw("brick", 2, 2, &[0, 1, 255, 16], None);
        let mut rec = RecordingTextureGl::new();
        let id = upload_miptex_rgba("brick", &raw, &mut rec);
        assert_eq!(id, 1);
        assert_eq!(rec.count_images(), 1);
        assert!(rec.commands.contains(&GlTextureCommand::Gen(1)));
        assert!(rec.commands.contains(&GlTextureCommand::Bind(GL_TEXTURE_2D, 1)));
        assert!(rec.commands.iter().any(|c| matches!(c, GlTextureCommand::TexImage2d { width: 2, height: 2, pixels: 16, .. })));
        // bad mip -> 0 and no GL traffic; null backend -> 0 (neutral default)
        let mut rec2 = RecordingTextureGl::new();
        assert_eq!(upload_miptex_rgba("bad", &[1, 2, 3], &mut rec2), 0);
        assert!(rec2.commands.is_empty());
        assert_eq!(upload_miptex_rgba("brick", &raw, &mut NullTextureGl), 0);
        // real backend construction is GL-call-free (safe headless)
        let _ = RealGlTextures::new();
    }

    #[test]
    fn backend_loader_drives_brush_textures() {
        let buf = build_bsp(HLBSP_VERSION, 1);
        let ctx = LoadContext::for_world();
        let loader = BackendTextureLoader::new(RecordingTextureGl::new());
        let m = load_brush_model(&buf, "maps/test.bsp", &ctx, &loader, None).unwrap();
        // Hand-built mips carry only 64 of the 256 level-0 bytes each:
        // only the first mip's slice (running into the following mip
        // headers) reaches 40+256 bytes inside the lump; the other two
        // are truncated at the lump end -> 0 (default-texture fallback),
        // exactly the C failure mapping for bad mips.
        assert_eq!(m.textures[0].gl_texturenum, 1);
        assert_eq!(m.textures[1].gl_texturenum, 0);
        assert_eq!(m.textures[2].gl_texturenum, 0);
        assert_eq!(loader.backend.borrow().count_images(), 1); // borrow dropped before free
        loader.free_texture(1);
        assert!(loader.backend.borrow().commands.contains(&GlTextureCommand::Delete(1)));
    }

    // ---- REALIZATION: surface tessellation ----
    #[test]
    fn build_polygon_mesh_matches_c_formulas() {
        let m = load_hand();
        let mesh = build_surface_polygons(&m, 0).unwrap();
        assert_eq!(mesh.verts.len(), 3);
        assert_eq!(mesh.elems, vec![0, 1, 2]);
        assert_eq!(mesh.verts[0].vertex, [0.0, 0.0, 0.0]);
        assert_eq!(mesh.verts[1].vertex, [16.0, 0.0, 0.0]);
        assert_eq!(mesh.verts[2].vertex, [0.0, 16.0, 0.0]);
        // plane normal (1,0,0); tangent vecs[0]; binormal -vecs[1]
        assert_eq!(mesh.verts[0].normal, [1.0, 0.0, 0.0]);
        assert_eq!(mesh.verts[0].tangent, [1.0, 0.0, 0.0]);
        assert_eq!(mesh.verts[0].binormal, [0.0, -1.0, 0.0]);
        // ST: dot/16x16 texture
        assert_eq!(mesh.verts[0].stcoord, [0.0, 0.0]);
        assert_eq!(mesh.verts[1].stcoord, [1.0, 0.0]);
        assert_eq!(mesh.verts[2].stcoord, [0.0, 1.0]);
        assert!(mesh.verts.iter().all(|v| v.color == [0xFF; 4]));
        // LM coords are finite and inside the single lightmap block-ish range
        assert!(mesh.verts.iter().all(|v| v.lmcoord.iter().all(|x| x.is_finite())));
    }

    #[test]
    fn tessellate_subdivides_and_stays_in_range() {
        let m = load_hand();
        let mesh = tessellate_polygon(&m, 0, 8.0).unwrap();
        assert!(mesh.verts.len() > 3, "16-unit triangle at tess 8 must cut: {:?}", mesh.verts.len());
        assert!(!mesh.elems.is_empty() && mesh.elems.len() % 3 == 0);
        let n = mesh.verts.len();
        assert!(mesh.elems.iter().all(|&e| (e as usize) < n));
        // huge/invalid tess sizes do not panic
        assert!(tessellate_polygon(&m, 0, 1e9).is_ok());
        assert!(tessellate_polygon(&m, 0, f32::NAN).is_ok());
        assert!(tessellate_polygon(&m, 99, 64.0).is_err());
        // no-arg compat shim is a no-op (real entry needs surf+model)
        mod_tesselate_polygon();
    }

    #[test]
    fn polygon_verts_reversed_edge_direction() {
        let mut m = load_hand();
        m.surfedges = vec![-1, -2, -3];
        let verts = surface_polygon_verts(&m, &m.surfaces[0]).unwrap();
        // negative edge -> v[1]: edge1 v[1]=vertex1 (16,0,0), edge2 -> vertex2
        assert_eq!(verts[0], m.vertexes[1].position);
        assert_eq!(verts[1], m.vertexes[2].position);
        assert_eq!(verts[2], m.vertexes[0].position);
    }
}
