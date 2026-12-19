//! Порт `xash3d/common/bspfile.h` — формат GoldSrc/Q1 BSP (brush models).
//!
//! Все структуры — `#[repr(C)]`, порядок полей и размеры сохранены 1-в-1
//! (формат на диске критичен к паддингу). C `int` -> `i32`, `short` -> `i16`,
//! `word`/`byte`/`vec_t` — canonical re-export из `xtypes` (см. DEDUP wave1D
//! в SUMMARY.md); `vec3_t` оставлен локальным массивом `[f32; 3]`.
//! Include guard не портирован. `Default` = нули, как C zero-init.

#![allow(non_camel_case_types)]

// --- Dep aliases (canonical xtypes; vec3_t kept local, see SUMMARY.md) ---
pub use xtypes::{byte, vec_t, word};
// C: `typedef vec_t vec3_t[3];` (xash3d_types.h:6-8) — KEPT local:
// canon `vec3_t` is the `Vec3` struct, while this BSP format uses
// `[f32; 3]` array semantics (array literals/indexing in fields & tests).
pub type vec3_t = [f32; 3];

// --- Versions / magic headers ---

/// Quake1 regular version (beta is 28).
pub const Q1BSP_VERSION: i32 = 29;
/// Half-Life regular version.
pub const HLBSP_VERSION: i32 = 30;
/// Extended lightmaps and expanded clipnodes limit.
pub const XTBSP_VERSION: i32 = 31;

/// Little-endian "XASH": `(('H'<<24)+('S'<<16)+('A'<<8)+'X')`.
pub const IDEXTRAHEADER: i32 =
    ((b'H' as i32) << 24) + ((b'S' as i32) << 16) + ((b'A' as i32) << 8) + (b'X' as i32);
/// Because version 1 was occupied by old versions of XashXT.
pub const EXTRA_VERSION: i32 = 2;

pub const DELUXEMAP_VERSION: i32 = 1;
/// Little-endian "QLIT": `(('T'<<24)+('I'<<16)+('L'<<8)+'Q')`.
pub const IDDELUXEMAPHEADER: i32 =
    ((b'T' as i32) << 24) + ((b'I' as i32) << 16) + ((b'L' as i32) << 8) + (b'Q' as i32);

// --- WorldCraft predefined angles ---

pub const ANGLE_UP: i32 = -1;
pub const ANGLE_DOWN: i32 = -2;

// --- bmodel limits (array-size constants are `usize`, rest `i32` as in C) ---

/// MAX_HULLS.
pub const MAX_MAP_HULLS: usize = 4;

// Surface flags: C `BIT(n)` = `1U << n`, hence `u32`.
/// Two-sided polygon (e.g. 'water4b').
pub const SURF_NOCULL: u32 = 1 << 0;
/// Plane should be negated.
pub const SURF_PLANEBACK: u32 = 1 << 1;
/// Sky surface.
pub const SURF_DRAWSKY: u32 = 1 << 2;
/// Culled by csg (was SURF_DRAWSPRITE).
pub const SURF_WATERCSG: u32 = 1 << 3;
/// Warp surface.
pub const SURF_DRAWTURB: u32 = 1 << 4;
/// Face without lightmap.
pub const SURF_DRAWTILED: u32 = 1 << 5;
/// Scrolled texture (was SURF_DRAWBACKGROUND).
pub const SURF_CONVEYOR: u32 = 1 << 6;
/// Caustics.
pub const SURF_UNDERWATER: u32 = 1 << 7;
/// It's a transparent texture (was SURF_DONTWARP).
pub const SURF_TRANSPARENT: u32 = 1 << 8;
/// Reflect surface (mirror).
pub const SURF_REFLECT: u32 = 1 << 31;

// Lightstyle management. `LM_STYLES` sizes `dface_t.styles`; `LS_*` are
// values stored in that `byte` array, hence `u8`.
/// MAXLIGHTMAPS.
pub const LM_STYLES: usize = 4;
pub const LS_NORMAL: u8 = 0x00;
pub const LS_UNUSED: u8 = 0xFE;
pub const LS_NONE: u8 = 0xFF;

/// Can be increased up to 2048 if needed.
pub const MAX_MAP_MODELS: i32 = 1024;
/// Unsigned short limit.
pub const MAX_MAP_BRUSHES: i32 = 32768;
/// Can be increased up to 32768 if needed.
pub const MAX_MAP_ENTITIES: i32 = 8192;
/// 512 kB should be enough.
pub const MAX_MAP_ENTSTRING: i32 = 0x80000;
/// Can be increased without problems.
pub const MAX_MAP_PLANES: i32 = 65536;
/// Because negative shorts are leafs.
pub const MAX_MAP_NODES: i32 = 32767;
/// Because negative shorts are contents.
pub const MAX_MAP_CLIPNODES: i32 = 32767;
/// Signed short limit.
pub const MAX_MAP_LEAFS: i32 = 32767;
/// Unsigned short limit.
pub const MAX_MAP_VERTS: i32 = 65535;
/// Unsigned short limit.
pub const MAX_MAP_FACES: i32 = 65535;
/// Unsigned short limit.
pub const MAX_MAP_MARKSURFACES: i32 = 65535;
/// In theory each face may have personal texinfo.
pub const MAX_MAP_TEXINFO: i32 = MAX_MAP_FACES;
/// Can be increased but not needed.
pub const MAX_MAP_EDGES: i32 = 0x100000;
/// Can be increased but not needed.
pub const MAX_MAP_SURFEDGES: i32 = 0x200000;
/// Can be increased but not needed.
pub const MAX_MAP_TEXTURES: i32 = 2048;
/// 32 Mb internal textures data.
pub const MAX_MAP_MIPTEX: i32 = 0x2000000;
/// 32 Mb lightmap raw data (can contain deluxemaps).
pub const MAX_MAP_LIGHTING: i32 = 0x2000000;
/// 8 Mb visdata.
pub const MAX_MAP_VISIBILITY: i32 = 0x800000;

// --- Lump ordering ---

pub const LUMP_ENTITIES: i32 = 0;
pub const LUMP_PLANES: i32 = 1;
/// Internal textures.
pub const LUMP_TEXTURES: i32 = 2;
pub const LUMP_VERTEXES: i32 = 3;
pub const LUMP_VISIBILITY: i32 = 4;
pub const LUMP_NODES: i32 = 5;
pub const LUMP_TEXINFO: i32 = 6;
pub const LUMP_FACES: i32 = 7;
pub const LUMP_LIGHTING: i32 = 8;
pub const LUMP_CLIPNODES: i32 = 9;
pub const LUMP_LEAFS: i32 = 10;
pub const LUMP_MARKSURFACES: i32 = 11;
pub const LUMP_EDGES: i32 = 12;
pub const LUMP_SURFEDGES: i32 = 13;
/// Internal submodels.
pub const LUMP_MODELS: i32 = 14;
pub const HEADER_LUMPS: usize = 15;

// Version 31: hull0 goes into LUMP_NODES, hull1 goes into LUMP_CLIPNODES,
/// hull2 goes into LUMP_CLIPNODES2, hull3 goes into LUMP_CLIPNODES3.
pub const LUMP_CLIPNODES2: i32 = 15;
pub const LUMP_CLIPNODES3: i32 = 16;

pub const HEADER_LUMPS_31: usize = 17;

/// Extension of dface_t.
pub const LUMP_FACES_EXTRADATA: i32 = 0;
/// Extension of dvertex_t.
pub const LUMP_VERTS_EXTRADATA: i32 = 1;
/// Cubemap description.
pub const LUMP_CUBEMAPS: i32 = 2;

/// Just for future expansions.
pub const EXTRA_LUMPS: usize = 8;

// Texture flags: C `BIT(0)`, hence `u32`.
/// Sky or slime, no lightmap or 256 subdivision.
pub const TEX_SPECIAL: u32 = 1 << 0;

// Ambient sound types (C anonymous enum -> constants, as in C usage).
/// Waterfall.
pub const AMBIENT_WATER: i32 = 0;
/// Wind.
pub const AMBIENT_SKY: i32 = 1;
/// Never used in quake.
pub const AMBIENT_SLIME: i32 = 2;
/// Never used in quake.
pub const AMBIENT_LAVA: i32 = 3;
/// Automatic ambient sounds. Sizes `dleaf_t.ambient_level`, hence `usize`.
pub const NUM_AMBIENTS: usize = 4;

// --- BSP file structures ---

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct dlump_t {
    pub fileofs: i32,
    pub filelen: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct dheader31_t {
    pub version: i32,
    pub lumps: [dlump_t; HEADER_LUMPS_31],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct dextrahdr_t {
    /// Must be little-endian XASH.
    pub id: i32,
    pub version: i32,
    pub lumps: [dlump_t; EXTRA_LUMPS],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct dheader_t {
    pub version: i32,
    pub lumps: [dlump_t; HEADER_LUMPS],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct dmodel_t {
    pub mins: vec3_t,
    pub maxs: vec3_t,
    /// For sounds or lights.
    pub origin: vec3_t,
    pub headnode: [i32; MAX_MAP_HULLS],
    /// Not including the solid leaf 0.
    pub visleafs: i32,
    pub firstface: i32,
    pub numfaces: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct dmiptexlump_t {
    pub nummiptex: i32,
    /// [nummiptex]
    pub dataofs: [i32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct dvertex_t {
    pub point: vec3_t,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct dplane_t {
    pub normal: vec3_t,
    pub dist: f32,
    /// PLANE_X - PLANE_ANYZ ? (C field name `type`, held as raw identifier)
    pub r#type: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct dnode_t {
    pub planenum: i32,
    /// Negative numbers are -(leafs + 1), not nodes.
    pub children: [i16; 2],
    /// For sphere culling.
    pub mins: [i16; 3],
    pub maxs: [i16; 3],
    pub firstface: word,
    /// Counting both sides.
    pub numfaces: word,
}

// Leaf 0 is the generic CONTENTS_SOLID leaf, used for all solid areas;
// all other leafs need visibility info.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct dleaf_t {
    pub contents: i32,
    /// -1 = no visibility info.
    pub visofs: i32,
    /// For frustum culling.
    pub mins: [i16; 3],
    pub maxs: [i16; 3],
    pub firstmarksurface: word,
    pub nummarksurfaces: word,
    /// Ambient sound level (0 - 255).
    pub ambient_level: [byte; NUM_AMBIENTS],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct dclipnode_t {
    pub planenum: i32,
    /// Negative numbers are contents.
    pub children: [i16; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct dtexinfo_t {
    /// Texmatrix [s/t][xyz offset].
    pub vecs: [[f32; 4]; 2],
    pub miptex: i32,
    pub flags: i32,
}

/// Leaf marksurfaces indexes.
pub type dmarkface_t = word;
/// Map surfedges.
pub type dsurfedge_t = i32;

// Note: that edge 0 is never used, because negative edge nums
// are used for counterclockwise use of the edge in a face.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct dedge_t {
    /// Vertex numbers.
    pub v: [word; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct dface_t {
    pub planenum: word,
    pub side: i16,
    /// We must support > 64k edges.
    pub firstedge: i32,
    pub numedges: i16,
    pub texinfo: i16,
    // Lighting info.
    pub styles: [byte; LM_STYLES],
    /// Start of [numstyles*surfsize] samples.
    pub lightofs: i32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    #[test]
    fn sizes_match_c_layout() {
        assert_eq!(size_of::<dlump_t>(), 8);
        assert_eq!(size_of::<dheader_t>(), 124); // 4 + 15*8
        assert_eq!(size_of::<dheader31_t>(), 140); // 4 + 17*8
        assert_eq!(size_of::<dextrahdr_t>(), 72); // 8 + 8*8
        assert_eq!(size_of::<dmodel_t>(), 64);
        assert_eq!(size_of::<dmiptexlump_t>(), 20);
        assert_eq!(size_of::<dvertex_t>(), 12);
        assert_eq!(size_of::<dplane_t>(), 20);
        assert_eq!(size_of::<dnode_t>(), 24);
        assert_eq!(size_of::<dleaf_t>(), 28);
        assert_eq!(size_of::<dclipnode_t>(), 8);
        assert_eq!(size_of::<dtexinfo_t>(), 40);
        assert_eq!(size_of::<dedge_t>(), 4);
        assert_eq!(size_of::<dface_t>(), 20);
        assert_eq!(size_of::<dmarkface_t>(), 2);
        assert_eq!(size_of::<dsurfedge_t>(), 4);
    }

    #[test]
    fn aligns_and_offsets() {
        assert_eq!(align_of::<dlump_t>(), 4);
        assert_eq!(align_of::<dvertex_t>(), 4);
        assert_eq!(align_of::<dedge_t>(), 2);
        assert_eq!(align_of::<dface_t>(), 4);
        assert_eq!(align_of::<dleaf_t>(), 4);

        assert_eq!(offset_of!(dmodel_t, headnode), 36);
        assert_eq!(offset_of!(dmodel_t, visleafs), 52);
        assert_eq!(offset_of!(dmodel_t, numfaces), 60);
        assert_eq!(offset_of!(dplane_t, dist), 12);
        assert_eq!(offset_of!(dplane_t, r#type), 16);
        assert_eq!(offset_of!(dnode_t, mins), 8);
        assert_eq!(offset_of!(dnode_t, firstface), 20);
        assert_eq!(offset_of!(dnode_t, numfaces), 22);
        assert_eq!(offset_of!(dleaf_t, mins), 8);
        assert_eq!(offset_of!(dleaf_t, firstmarksurface), 20);
        assert_eq!(offset_of!(dleaf_t, ambient_level), 24);
        assert_eq!(offset_of!(dtexinfo_t, miptex), 32);
        assert_eq!(offset_of!(dface_t, side), 2);
        assert_eq!(offset_of!(dface_t, firstedge), 4);
        assert_eq!(offset_of!(dface_t, texinfo), 10);
        assert_eq!(offset_of!(dface_t, styles), 12);
        assert_eq!(offset_of!(dface_t, lightofs), 16);
        assert_eq!(offset_of!(dheader_t, lumps), 4);
        assert_eq!(offset_of!(dextrahdr_t, lumps), 8);
    }

    #[test]
    fn default_zero_init_smoke() {
        assert_eq!(dlump_t::default().filelen, 0);
        assert_eq!(dheader_t::default().lumps.len(), 15);
        assert_eq!(dheader31_t::default().lumps.len(), 17);
        assert_eq!(dextrahdr_t::default().lumps.len(), 8);
        assert_eq!(dmodel_t::default().headnode, [0; 4]);
        assert_eq!(dplane_t::default().r#type, 0);
        assert_eq!(dleaf_t::default().ambient_level, [0; NUM_AMBIENTS]);
        assert_eq!(dface_t::default().styles, [0; LM_STYLES]);
        assert_eq!(dtexinfo_t::default().vecs, [[0.0; 4]; 2]);
        assert_eq!(dvertex_t::default().point, [0.0; 3]);
        assert_eq!(dedge_t::default().v, [0; 2]);
    }

    #[test]
    fn magic_headers_and_flags() {
        assert_eq!(IDEXTRAHEADER, 0x4853_4158);
        assert_eq!(IDEXTRAHEADER.to_le_bytes(), *b"XASH");
        assert_eq!(IDDELUXEMAPHEADER, 0x5449_4C51);
        assert_eq!(IDDELUXEMAPHEADER.to_le_bytes(), *b"QLIT");
        assert_eq!(SURF_REFLECT, 1u32 << 31);
        assert_eq!(SURF_NOCULL, 1);
        assert_eq!(TEX_SPECIAL, 1);
        assert_eq!(Q1BSP_VERSION, 29);
        assert_eq!(HLBSP_VERSION, 30);
        assert_eq!(XTBSP_VERSION, 31);
        assert_eq!(ANGLE_UP, -1);
        assert_eq!(NUM_AMBIENTS, 4);
    }
}
