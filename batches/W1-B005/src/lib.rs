//! Port of `xash3d/common/com_model.h` (412 lines) — engine model format.
//!
//! All structs are `#[repr(C)]` with C field order/types preserved exactly,
//! so 64-bit sizes/offsets match the C original. C pointers become raw
//! `*mut T` (null = default). There are no function-pointer fields in this
//! header (verified), so no fn-pointer placeholders were needed.
//!
//! Referenced types from other headers are inlined locally, minimally,
//! and marked `integrator: dedup`:
//! - `bspfile.h`: `MAX_MAP_HULLS`, `dmodel_t`, `dclipnode_t` (exact layouts).
//! - `custom.h` (engine/): `resourcetype_t`, `resource_t`, `customization_t`
//!   (exact layouts; `_resourceinfo_t`/`resourceinfo_t` and `RES_*`/`FCUST_*`
//!   are not referenced by `com_model.h` and are not ported).
//! - `const.h`: `color24` (exact layout, 3 bytes).
//! - `xash3d_types.h`: `byte`, `vec_t`, `vec2_t`, `vec3_t`, `qboolean`.
//!   `qboolean` is a `#[repr(C)]` enum (4 bytes), not `bool`, to preserve
//!   C sizes (same approach as W0-B020).
//! - `cl_entity.h`: `efrag_s` referenced only via `mleaf_t.efrags`;
//!   ported exactly (4 pointers) over an opaque `cl_entity_s` stub.
//!
//! C keyword field `type` is renamed to `type_` (ABI unaffected).
//! C `char` is `c_char` (i8 on Linux x86_64), `void *` is `*mut c_void`.

#![allow(non_camel_case_types, non_snake_case)]

use std::os::raw::{c_char, c_void};

// ---- constants from com_model.h ----

/// C: `#define STUDIO_RENDER 1`
pub const STUDIO_RENDER: i32 = 1;
/// C: `#define STUDIO_EVENTS 2`
pub const STUDIO_EVENTS: i32 = 2;
/// C: `#define ZISCALE ((float)0x8000)`
pub const ZISCALE: f32 = 0x8000 as f32;
/// C: `#define MIPLEVELS 4`
pub const MIPLEVELS: usize = 4;
/// C: `#define VERTEXSIZE 7`
pub const VERTEXSIZE: usize = 7;
/// C: `#define MAXLIGHTMAPS 4`
pub const MAXLIGHTMAPS: usize = 4;
/// C: `#define NUM_AMBIENTS 4`
pub const NUM_AMBIENTS: usize = 4;
/// C: `#define MAX_SCOREBOARDNAME 32`
pub const MAX_SCOREBOARDNAME: usize = 32;
/// C: `#define MAX_INFO_STRING 256`
pub const MAX_INFO_STRING: usize = 256;

// ---- from bspfile.h (integrator: dedup) ----

/// C (bspfile.h): `#define MAX_MAP_HULLS 4`
pub const MAX_MAP_HULLS: usize = 4;

// ---- from xash3d_types.h (integrator: dedup) ----

/// DEDUP wave1: `byte`/`vec_t`/`vec2_t`/`qboolean` identical to canon
/// `xtypes` (same 4-byte `#[repr(C)]` enum, `False=0`/`True=1`, same
/// `From<bool>`/`From<qboolean> for bool`) — local defs removed, names
/// preserved via re-export. `FALSE`/`TRUE` are canon `QFALSE`/`QTRUE`
/// under this header's original names.
pub use xtypes::qboolean;
pub use xtypes::{byte, vec2_t, vec_t};
pub use xtypes::{QFALSE as FALSE, QTRUE as TRUE};

/// C: `typedef vec_t vec3_t[3];`
/// KEPT local (DEDUP wave1): canon `vec3_t` is struct `Vec3 {x,y,z}`,
/// here a C array `[vec_t; 3]` — different type shape, not replaced.
pub type vec3_t = [vec_t; 3];

// ---- from const.h (integrator: dedup) ----

/// C: `typedef struct { byte r, g, b; } color24;` (3 bytes, align 1)
/// KEPT local (DEDUP wave1): canon `color24` is flat `[u8; 3]`, here a
/// named-field struct — different type shape, not replaced.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct color24 {
    pub r: byte,
    pub g: byte,
    pub b: byte,
}

// ---- from bspfile.h: dmodel_t / dclipnode_t (integrator: dedup) ----

/// C (bspfile.h): `typedef struct { vec3_t mins, maxs, origin; int headnode[MAX_MAP_HULLS]; int visleafs, firstface, numfaces; } dmodel_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct dmodel_t {
    pub mins: vec3_t,
    pub maxs: vec3_t,
    pub origin: vec3_t,
    pub headnode: [i32; MAX_MAP_HULLS],
    pub visleafs: i32,
    pub firstface: i32,
    pub numfaces: i32,
}

/// C (bspfile.h): `typedef struct { int planenum; short children[2]; } dclipnode_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct dclipnode_t {
    pub planenum: i32,
    pub children: [i16; 2],
}

// ---- from custom.h (integrator: dedup) ----

/// C (custom.h): `typedef enum { t_sound=0, t_skin, t_model, t_decal, t_generic, t_eventscript, t_world } resourcetype_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum resourcetype_t {
    #[default]
    t_sound = 0,
    t_skin = 1,
    t_model = 2,
    t_decal = 3,
    t_generic = 4,
    t_eventscript = 5,
    t_world = 6,
}

/// C (custom.h): `typedef struct resource_s { ... } resource_t;` (exact layout)
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct resource_t {
    pub szFileName: [c_char; 64],
    pub type_: resourcetype_t,
    pub nIndex: i32,
    pub nDownloadSize: i32,
    pub ucFlags: u8,
    pub rgucMD5_hash: [u8; 16],
    pub playernum: u8,
    pub rguc_reserved: [u8; 32],
    pub pNext: *mut resource_t,
    pub pPrev: *mut resource_t,
}

impl Default for resource_t {
    fn default() -> Self {
        Self {
            szFileName: [0; 64],
            type_: resourcetype_t::default(),
            nIndex: 0,
            nDownloadSize: 0,
            ucFlags: 0,
            rgucMD5_hash: [0; 16],
            playernum: 0,
            rguc_reserved: [0; 32],
            pNext: std::ptr::null_mut(),
            pPrev: std::ptr::null_mut(),
        }
    }
}

/// C (custom.h): `typedef struct customization_s { ... } customization_t;` (exact layout)
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct customization_t {
    pub bInUse: qboolean,
    pub resource: resource_t,
    pub bTranslated: qboolean,
    pub nUserData1: i32,
    pub nUserData2: i32,
    pub pInfo: *mut c_void,
    pub pBuffer: *mut c_void,
    pub pNext: *mut customization_t,
}

// ---- from cl_entity.h: efrag_s (integrator: dedup; cl_entity_s opaque stub) ----

/// Opaque placeholder for `cl_entity_s` (defined in `cl_entity.h`, not in
/// `com_model.h`); only referenced behind a pointer in `efrag_s`.
#[allow(dead_code)]
pub struct cl_entity_s {
    _opaque: (),
}

/// C (cl_entity.h): `typedef struct efrag_s { struct mleaf_s *leaf; struct efrag_s *leafnext; struct cl_entity_s *entity; struct efrag_s *entnext; } efrag_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct efrag_s {
    pub leaf: *mut mleaf_t,
    pub leafnext: *mut efrag_s,
    pub entity: *mut cl_entity_s,
    pub entnext: *mut efrag_s,
}
/// Alias matching C `efrag_t` typedef name.
pub type efrag_t = efrag_s;

// ---- enums from com_model.h ----

/// C: `typedef enum { mod_bad=-1, mod_brush, mod_sprite, mod_alias, mod_studio } modtype_t;`
/// `#[default]` is `mod_brush` (= 0, the C zero-initialized value).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum modtype_t {
    mod_bad = -1,
    #[default]
    mod_brush = 0,
    mod_sprite = 1,
    mod_alias = 2,
    mod_studio = 3,
}

/// C: `typedef enum { SPR_SINGLE=0, SPR_GROUP, SPR_ANGLED } spriteframetype_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum spriteframetype_t {
    #[default]
    SPR_SINGLE = 0,
    SPR_GROUP = 1,
    SPR_ANGLED = 2,
}

// ---- structs from com_model.h (in C order) ----

/// C: `typedef struct mplane_s { vec3_t normal; float dist; byte type, signbits, pad[2]; } mplane_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct mplane_t {
    pub normal: vec3_t,
    pub dist: f32,
    pub type_: byte,
    pub signbits: byte,
    pub pad: [byte; 2],
}

/// C: `typedef struct { vec3_t position; } mvertex_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct mvertex_t {
    pub position: vec3_t,
}

/// C: `typedef struct { unsigned short v[2]; unsigned int cachededgeoffset; } medge_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct medge_t {
    pub v: [u16; 2],
    pub cachededgeoffset: u32,
}

/// C: `typedef struct texture_s { ... } texture_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct texture_t {
    pub name: [c_char; 16],
    pub width: u32,
    pub height: u32,
    pub gl_texturenum: i32,
    pub texturechain: *mut msurface_t,
    pub anim_total: i32,
    pub anim_min: i32,
    pub anim_max: i32,
    pub anim_next: *mut texture_t,
    pub alternate_anims: *mut texture_t,
    pub fb_texturenum: u16,
    pub dt_texturenum: u16,
    pub unused: [u32; 2],
    pub unused1: u16,
    pub nm_texturenum: u16,
}

/// C: `typedef struct { float vecs[2][4]; float mipadjust; texture_t *texture; int flags; } mtexinfo_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct mtexinfo_t {
    pub vecs: [[f32; 4]; 2],
    pub mipadjust: f32,
    pub texture: *mut texture_t,
    pub flags: i32,
}

/// C: `typedef struct glvert_s { ... } glvert_t;` (C comment says 73 bytes; actual C layout 76)
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct glvert_t {
    pub vertex: vec3_t,
    pub normal: vec3_t,
    pub stcoord: vec2_t,
    pub lmcoord: vec2_t,
    pub sccoord: vec2_t,
    pub tangent: vec3_t,
    pub binormal: vec3_t,
    pub color: [byte; 4],
}

/// C: `typedef struct glpoly_s { struct glpoly_s *next, *chain; int numverts, flags; float verts[4][VERTEXSIZE]; } glpoly_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct glpoly_t {
    pub next: *mut glpoly_t,
    pub chain: *mut glpoly_t,
    pub numverts: i32,
    pub flags: i32,
    pub verts: [[f32; VERTEXSIZE]; 4],
}

/// C: `typedef struct mnode_s { ... } mnode_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct mnode_t {
    pub contents: i32,
    pub visframe: i32,
    pub minmaxs: [f32; 6],
    pub parent: *mut mnode_t,
    pub plane: *mut mplane_t,
    pub children: [*mut mnode_t; 2],
    pub firstsurface: u16,
    pub numsurfaces: u16,
}

/// C: `struct decal_s { ... };` — `typedef struct decal_s decal_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct decal_t {
    pub pnext: *mut decal_t,
    pub psurface: *mut msurface_t,
    pub dx: f32,
    pub dy: f32,
    pub scale: f32,
    pub texture: i16,
    pub flags: byte,
    pub entityIndex: i16,
    pub position: vec3_t,
    pub saxis: vec3_t,
    pub mesh: *mut msurfmesh_t,
    pub reserved: [i32; 4],
}

/// C: `typedef struct mleaf_s { ... } mleaf_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct mleaf_t {
    pub contents: i32,
    pub visframe: i32,
    pub minmaxs: [f32; 6],
    pub parent: *mut mnode_t,
    pub compressed_vis: *mut byte,
    pub efrags: *mut efrag_s,
    pub firstmarksurface: *mut *mut msurface_t,
    pub nummarksurfaces: i32,
    pub compressed_pas: *mut byte,
    pub ambient_sound_level: [byte; NUM_AMBIENTS],
}

/// C: `struct msurface_s { ... };` — `typedef struct msurface_s msurface_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct msurface_t {
    pub visframe: i32,
    pub plane: *mut mplane_t,
    pub flags: i32,
    pub firstedge: i32,
    pub numedges: i32,
    pub texturemins: [i16; 2],
    pub extents: [i16; 2],
    pub light_s: i32,
    pub light_t: i32,
    pub polys: *mut glpoly_t,
    pub texturechain: *mut msurface_t,
    pub texinfo: *mut mtexinfo_t,
    pub dlightframe: i32,
    pub dlightbits: i32,
    pub lightmaptexturenum: i32,
    pub styles: [byte; MAXLIGHTMAPS],
    pub cached_light: [i32; MAXLIGHTMAPS],
    pub lightmapchain: *mut msurface_t,
    pub samples: *mut color24,
    pub pdecals: *mut decal_t,
}

/// C: `typedef struct msurfmesh_s { ... } msurfmesh_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct msurfmesh_t {
    pub numVerts: u16,
    pub numElems: u16,
    pub startVert: u32,
    pub startElem: u32,
    pub verts: *mut glvert_t,
    pub elems: *mut u16,
    pub surf: *mut msurface_t,
    pub next: *mut msurfmesh_t,
}

/// C: `typedef struct mextrasurf_s { ... } mextrasurf_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct mextrasurf_t {
    pub mins: vec3_t,
    pub maxs: vec3_t,
    pub origin: vec3_t,
    pub mesh: *mut msurfmesh_t,
    pub dlight_s: i32,
    pub dlight_t: i32,
    pub mirrortexturenum: i32,
    pub mirrormatrix: [[f32; 4]; 4],
    pub mirrorchain: *mut mextrasurf_t,
    pub detailchain: *mut mextrasurf_t,
    pub deluxemap: *mut color24,
    pub reserved: [i32; 32],
}

/// C: `typedef struct hull_s { ... } hull_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct hull_t {
    pub clipnodes: *mut dclipnode_t,
    pub planes: *mut mplane_t,
    pub firstclipnode: i32,
    pub lastclipnode: i32,
    pub clip_mins: vec3_t,
    pub clip_maxs: vec3_t,
}

/// C: `typedef struct cache_user_s { void *data; } cache_user_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct cache_user_t {
    pub data: *mut c_void,
}

/// C: `typedef struct model_s { ... } model_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct model_t {
    pub name: [c_char; 64],
    pub needload: qboolean,
    pub type_: modtype_t,
    pub numframes: i32,
    pub mempool: *mut byte,
    pub flags: i32,
    pub mins: vec3_t,
    pub maxs: vec3_t,
    pub radius: f32,
    pub firstmodelsurface: i32,
    pub nummodelsurfaces: i32,
    pub numsubmodels: i32,
    pub submodels: *mut dmodel_t,
    pub numplanes: i32,
    pub planes: *mut mplane_t,
    pub numleafs: i32,
    pub leafs: *mut mleaf_t,
    pub numvertexes: i32,
    pub vertexes: *mut mvertex_t,
    pub numedges: i32,
    pub edges: *mut medge_t,
    pub numnodes: i32,
    pub nodes: *mut mnode_t,
    pub numtexinfo: i32,
    pub texinfo: *mut mtexinfo_t,
    pub numsurfaces: i32,
    pub surfaces: *mut msurface_t,
    pub numsurfedges: i32,
    pub surfedges: *mut i32,
    pub numclipnodes: i32,
    pub clipnodes: *mut dclipnode_t,
    pub nummarksurfaces: i32,
    pub marksurfaces: *mut *mut msurface_t,
    pub hulls: [hull_t; MAX_MAP_HULLS],
    pub numtextures: i32,
    pub textures: *mut *mut texture_t,
    pub visdata: *mut byte,
    pub lightdata: *mut color24,
    pub entities: *mut c_char,
    pub cache: cache_user_t,
}

impl Default for model_t {
    fn default() -> Self {
        Self {
            name: [0; 64],
            needload: qboolean::default(),
            type_: modtype_t::default(),
            numframes: 0,
            mempool: std::ptr::null_mut(),
            flags: 0,
            mins: [0.0; 3],
            maxs: [0.0; 3],
            radius: 0.0,
            firstmodelsurface: 0,
            nummodelsurfaces: 0,
            numsubmodels: 0,
            submodels: std::ptr::null_mut(),
            numplanes: 0,
            planes: std::ptr::null_mut(),
            numleafs: 0,
            leafs: std::ptr::null_mut(),
            numvertexes: 0,
            vertexes: std::ptr::null_mut(),
            numedges: 0,
            edges: std::ptr::null_mut(),
            numnodes: 0,
            nodes: std::ptr::null_mut(),
            numtexinfo: 0,
            texinfo: std::ptr::null_mut(),
            numsurfaces: 0,
            surfaces: std::ptr::null_mut(),
            numsurfedges: 0,
            surfedges: std::ptr::null_mut(),
            numclipnodes: 0,
            clipnodes: std::ptr::null_mut(),
            nummarksurfaces: 0,
            marksurfaces: std::ptr::null_mut(),
            hulls: [hull_t::default(); MAX_MAP_HULLS],
            numtextures: 0,
            textures: std::ptr::null_mut(),
            visdata: std::ptr::null_mut(),
            lightdata: std::ptr::null_mut(),
            entities: std::ptr::null_mut(),
            cache: cache_user_t::default(),
        }
    }
}

/// C: `typedef struct alight_s { int ambientlight, shadelight; vec3_t color; float *plightvec; } alight_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct alight_t {
    pub ambientlight: i32,
    pub shadelight: i32,
    pub color: vec3_t,
    pub plightvec: *mut f32,
}

/// C: `typedef struct auxvert_s { float fv[3]; } auxvert_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct auxvert_t {
    pub fv: [f32; 3],
}

/// C: `typedef struct player_info_s { ... } player_info_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct player_info_t {
    pub userid: i32,
    pub userinfo: [c_char; MAX_INFO_STRING],
    pub name: [c_char; MAX_SCOREBOARDNAME],
    pub spectator: i32,
    pub ping: i32,
    pub packet_loss: i32,
    pub model: [c_char; 64],
    pub topcolor: i32,
    pub bottomcolor: i32,
    pub renderframe: i32,
    pub gaitsequence: i32,
    pub gaitframe: f32,
    pub gaityaw: f32,
    pub prevgaitorigin: vec3_t,
    pub customdata: customization_t,
}

impl Default for player_info_t {
    fn default() -> Self {
        Self {
            userid: 0,
            userinfo: [0; MAX_INFO_STRING],
            name: [0; MAX_SCOREBOARDNAME],
            spectator: 0,
            ping: 0,
            packet_loss: 0,
            model: [0; 64],
            topcolor: 0,
            bottomcolor: 0,
            renderframe: 0,
            gaitsequence: 0,
            gaitframe: 0.0,
            gaityaw: 0.0,
            prevgaitorigin: [0.0; 3],
            customdata: customization_t::default(),
        }
    }
}

/// C: `typedef struct mspriteframe_s { ... } mspriteframe_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct mspriteframe_t {
    pub width: i32,
    pub height: i32,
    pub up: f32,
    pub down: f32,
    pub left: f32,
    pub right: f32,
    pub gl_texturenum: i32,
}

/// C: `typedef struct { int numframes; float *intervals; mspriteframe_t *frames[1]; } mspritegroup_t;`
/// Note: `frames[1]` is a C flexible-array idiom; ported as `[T; 1]` exactly.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct mspritegroup_t {
    pub numframes: i32,
    pub intervals: *mut f32,
    pub frames: [*mut mspriteframe_t; 1],
}

/// C: `typedef struct { spriteframetype_t type; mspriteframe_t *frameptr; } mspriteframedesc_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct mspriteframedesc_t {
    pub type_: spriteframetype_t,
    pub frameptr: *mut mspriteframe_t,
}

/// C: `typedef struct { short type, texFormat; int maxwidth, maxheight, numframes, radius, facecull, synctype; mspriteframedesc_t frames[1]; } msprite_t;`
/// Note: `frames[1]` flexible-array idiom; ported as `[T; 1]` exactly.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct msprite_t {
    pub type_: i16,
    pub texFormat: i16,
    pub maxwidth: i32,
    pub maxheight: i32,
    pub numframes: i32,
    pub radius: i32,
    pub facecull: i32,
    pub synctype: i32,
    pub frames: [mspriteframedesc_t; 1],
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    #[test]
    fn consts_match_c() {
        assert_eq!(STUDIO_RENDER, 1);
        assert_eq!(STUDIO_EVENTS, 2);
        assert_eq!(ZISCALE, 32768.0);
        assert_eq!(MIPLEVELS, 4);
        assert_eq!(VERTEXSIZE, 7);
        assert_eq!(MAXLIGHTMAPS, 4);
        assert_eq!(NUM_AMBIENTS, 4);
        assert_eq!(MAX_SCOREBOARDNAME, 32);
        assert_eq!(MAX_INFO_STRING, 256);
        assert_eq!(MAX_MAP_HULLS, 4);
    }

    #[test]
    fn enums_match_c() {
        assert_eq!(modtype_t::mod_bad as i32, -1);
        assert_eq!(modtype_t::mod_brush as i32, 0);
        assert_eq!(modtype_t::mod_sprite as i32, 1);
        assert_eq!(modtype_t::mod_alias as i32, 2);
        assert_eq!(modtype_t::mod_studio as i32, 3);
        assert_eq!(modtype_t::default(), modtype_t::mod_brush);
        assert_eq!(spriteframetype_t::SPR_SINGLE as i32, 0);
        assert_eq!(spriteframetype_t::SPR_GROUP as i32, 1);
        assert_eq!(spriteframetype_t::SPR_ANGLED as i32, 2);
        assert_eq!(qboolean::False as i32, 0);
        assert_eq!(qboolean::True as i32, 1);
        assert_eq!(resourcetype_t::t_world as i32, 6);
        assert_eq!(size_of::<qboolean>(), 4);
        assert_eq!(size_of::<modtype_t>(), 4);
        assert_eq!(size_of::<spriteframetype_t>(), 4);
    }

    #[test]
    fn sizes_64bit_match_c() {
        // Sizes computed from the C layout on LP64 (x86_64 Linux).
        assert_eq!(size_of::<color24>(), 3);
        assert_eq!(align_of::<color24>(), 1);
        assert_eq!(size_of::<mplane_t>(), 20);
        assert_eq!(size_of::<mvertex_t>(), 12);
        assert_eq!(size_of::<medge_t>(), 8);
        assert_eq!(size_of::<texture_t>(), 88);
        assert_eq!(size_of::<mtexinfo_t>(), 56);
        assert_eq!(size_of::<glvert_t>(), 76);
        assert_eq!(size_of::<glpoly_t>(), 136);
        assert_eq!(size_of::<mnode_t>(), 72);
        assert_eq!(size_of::<decal_t>(), 88);
        assert_eq!(size_of::<mleaf_t>(), 88);
        assert_eq!(size_of::<msurface_t>(), 128);
        assert_eq!(size_of::<msurfmesh_t>(), 48);
        assert_eq!(size_of::<mextrasurf_t>(), 280);
        assert_eq!(size_of::<hull_t>(), 48);
        assert_eq!(size_of::<cache_user_t>(), 8);
        assert_eq!(size_of::<model_t>(), 544);
        assert_eq!(size_of::<alight_t>(), 32);
        assert_eq!(size_of::<auxvert_t>(), 12);
        assert_eq!(size_of::<player_info_t>(), 600);
        assert_eq!(size_of::<mspriteframe_t>(), 28);
        assert_eq!(size_of::<mspritegroup_t>(), 24);
        assert_eq!(size_of::<mspriteframedesc_t>(), 16);
        assert_eq!(size_of::<msprite_t>(), 48);
        // dep types
        assert_eq!(size_of::<dmodel_t>(), 64);
        assert_eq!(size_of::<dclipnode_t>(), 8);
        assert_eq!(size_of::<resource_t>(), 144);
        assert_eq!(size_of::<customization_t>(), 192);
        assert_eq!(size_of::<efrag_s>(), 32);
    }

    #[test]
    fn offsets_match_c() {
        assert_eq!(offset_of!(mplane_t, dist), 12);
        assert_eq!(offset_of!(mplane_t, type_), 16);
        assert_eq!(offset_of!(texture_t, texturechain), 32);
        assert_eq!(offset_of!(texture_t, nm_texturenum), 86);
        assert_eq!(offset_of!(mnode_t, parent), 32);
        assert_eq!(offset_of!(mnode_t, children), 48);
        assert_eq!(offset_of!(msurface_t, lightmapchain), 104);
        assert_eq!(offset_of!(msurface_t, pdecals), 120);
        assert_eq!(offset_of!(model_t, needload), 64);
        assert_eq!(offset_of!(model_t, type_), 68);
        assert_eq!(offset_of!(model_t, mins), 92);
        assert_eq!(offset_of!(model_t, hulls), 304);
        assert_eq!(offset_of!(model_t, cache), 536);
        assert_eq!(offset_of!(player_info_t, customdata), 408);
        assert_eq!(offset_of!(decal_t, position), 36);
        assert_eq!(offset_of!(mleaf_t, compressed_pas), 72);
    }

    #[test]
    fn defaults_are_zero_and_null() {
        let m = model_t::default();
        assert_eq!(m.name, [0; 64]);
        assert_eq!(m.needload, qboolean::False);
        assert_eq!(m.type_, modtype_t::mod_brush);
        assert_eq!(m.numframes, 0);
        assert!(m.mempool.is_null());
        assert!(m.submodels.is_null());
        assert!(m.planes.is_null());
        assert!(m.leafs.is_null());
        assert!(m.surfaces.is_null());
        assert!(m.cache.data.is_null());
        assert_eq!(m.hulls.len(), MAX_MAP_HULLS);
        assert_eq!(m.hulls[0].firstclipnode, 0);
        assert!(m.hulls[0].clipnodes.is_null());

        let p = player_info_t::default();
        assert_eq!(p.userid, 0);
        assert_eq!(p.userinfo.len(), MAX_INFO_STRING);
        assert_eq!(p.name.len(), MAX_SCOREBOARDNAME);
        assert_eq!(p.customdata.bInUse, qboolean::False);
        assert_eq!(p.customdata.resource.rgucMD5_hash, [0; 16]);
        assert!(p.customdata.pNext.is_null());

        let pl = mplane_t::default();
        assert_eq!(pl.normal, [0.0; 3]);
        assert_eq!(pl.dist, 0.0);
        assert_eq!(pl.pad, [0; 2]);

        let t = texture_t::default();
        assert!(t.texturechain.is_null() && t.anim_next.is_null());
        assert_eq!(t.width, 0);

        let s = msprite_t::default();
        assert_eq!(s.type_, 0);
        assert_eq!(s.frames.len(), 1);
        assert_eq!(s.frames[0].type_, spriteframetype_t::SPR_SINGLE);
        assert!(s.frames[0].frameptr.is_null());

        let c = color24 { r: 10, g: 20, b: 30 };
        assert_eq!((c.r, c.g, c.b), (10, 20, 30));

        let a = alight_t::default();
        assert!(a.plightvec.is_null());
        assert_eq!(a.color, [0.0; 3]);
    }
}
