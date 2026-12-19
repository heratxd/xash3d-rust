//! Port of `xash3d/engine/common/pm_surface.c` (175 lines): surface tracing.
//!
//! The C file contains **no texture-name / material / surface-flags tables**:
//! it only walks a brush model's BSP node tree, finds the `msurface_t` the
//! trace line crossed, and (for [`PM_TraceTexture`]) returns that surface's
//! `texinfo->texture->name`. That logic is ported faithfully, including the
//! signedness/truncation casts and the C quirk in the rotation path (the
//! original `start`/`end`, not `start_l`/`end_l`, is fed to
//! `Matrix4x4_VectorITransform` — preserved and noted at the call site).
//!
//! C pointers are replaced by owned arenas + indices (`model->surfaces + n`
//! becomes a surface index, `&model->nodes[hull->firstclipnode]` a node
//! index, `node->children[i]` a node index). The local types below are
//! **minimal stubs** holding only the fields `pm_surface.c` reads; the full
//! definitions live in `xash3d/common/com_model.h` / `pm_defs.h` and are to
//! be deduplicated against those on integration (see `SUMMARY.md`, NEEDS).
//! Null-pointer dereferences that are UB in C (null `texinfo`, out-of-range
//! surface/node indices) become safe `None`/`continue` here.

#![forbid(unsafe_code)]
#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

/// C: `typedef float vec3_t[3];` (engine/common/mathlib.h).
pub type vec3_t = [f32; 3];
/// C: `typedef float matrix4x4[4][4];`.
pub type matrix4x4 = [[f32; 4]; 4];

/// C: `#define PITCH 0` (engine/common/mathlib.h).
pub const PITCH: usize = 0;
/// C: `#define YAW 1`.
pub const YAW: usize = 1;
/// C: `#define ROLL 2`.
pub const ROLL: usize = 2;

/// C: `#define M_PI2 (float)6.28318530717958647692`.
pub const M_PI2: f32 = 6.283185_3;

/// C: `#define CONTENTS_EMPTY -1` (common/const.h). Leaf check in
/// `PM_RecursiveSurfCheck` is `contents < 0`, i.e. any leaf.
pub const CONTENTS_EMPTY: i32 = -1;

// ---------------------------------------------------------------------------
// Minimal stub types (dedup: full versions in com_model.h / pm_defs.h)
// ---------------------------------------------------------------------------

/// C: `modtype_t` (common/com_model.h). Only the `mod_brush` comparison is
/// used by this file.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModType {
    #[default]
    Bad = -1,
    Brush = 0,
    Sprite = 1,
    Alias = 2,
    Studio = 3,
}

/// C: `mod_brush`.
pub const mod_brush: ModType = ModType::Brush;

/// Dedup stub of C `mplane_t` (common/com_model.h): all fields, same order.
/// `typ` is C's `type` (`byte type; // for fast side tests`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MPlane {
    pub normal: vec3_t,
    pub dist: f32,
    pub typ: u8,
    pub signbits: u8,
    pub pad: [u8; 2],
}

impl Default for MPlane {
    fn default() -> Self {
        Self {
            normal: [0.0; 3],
            dist: 0.0,
            typ: 0,
            signbits: 0,
            pad: [0; 2],
        }
    }
}

impl MPlane {
    /// Convenience (not in C): axial plane `axis` (0=x, 1=y, 2=z) at
    /// distance `dist`, with matching unit normal.
    pub fn axial(axis: u8, dist: f32) -> Self {
        let mut normal = [0.0f32; 3];
        if (axis as usize) < 3 {
            normal[axis as usize] = 1.0;
        }
        Self {
            normal,
            dist,
            typ: axis,
            signbits: 0,
            pad: [0; 2],
        }
    }

    /// C `PlaneDiff(point, plane)` (mathlib.h): type < 3 fast path, else
    /// `DotProduct(point, normal) - dist`.
    pub fn plane_diff(&self, p: vec3_t) -> f32 {
        if self.typ < 3 {
            p[self.typ as usize] - self.dist
        } else {
            dot_product(p, self.normal) - self.dist
        }
    }
}

/// C name of [`MPlane`].
pub type mplane_t = MPlane;

/// Dedup stub of C `texture_t` (common/com_model.h): only `name` is read
/// by `pm_surface.c`; the remaining C fields (sizes, chains, ...) are
/// omitted until integration.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Texture {
    /// C: `char name[16]`.
    pub name: [u8; 16],
}

impl Texture {
    /// Build from a texture name, truncating to the 16-byte C field.
    pub fn from_name(name: &str) -> Self {
        let mut bytes = [0u8; 16];
        let src = name.as_bytes();
        let n = src.len().min(16);
        bytes[..n].copy_from_slice(&src[..n]);
        Self { name: bytes }
    }

    /// The C string in `name`: bytes up to the first NUL (or all 16).
    pub fn name_str(&self) -> &str {
        let end = self
            .name
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(self.name.len());
        core::str::from_utf8(&self.name[..end]).unwrap_or("")
    }
}

/// C name of [`Texture`].
pub type texture_t = Texture;

/// Dedup stub of C `mtexinfo_t` (common/com_model.h): all four fields;
/// C's `texture_t *texture` becomes an owned `Option<Texture>` here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MTexInfo {
    /// C: `float vecs[2][4]` — `[s/t]` unit vectors, `[i][3]` is the offset.
    pub vecs: [[f32; 4]; 2],
    /// C: `float mipadjust`.
    pub mipadjust: f32,
    /// C: `texture_t *texture` (null → `None`).
    pub texture: Option<Texture>,
    /// C: `int flags` — sky/slime etc.; not read by this file.
    pub flags: i32,
}

impl Default for MTexInfo {
    fn default() -> Self {
        Self {
            vecs: [[0.0; 4]; 2],
            mipadjust: 0.0,
            texture: None,
            flags: 0,
        }
    }
}

/// C name of [`MTexInfo`].
pub type mtexinfo_t = MTexInfo;

/// Dedup stub of C `struct msurface_s` (common/com_model.h): only the
/// fields `pm_surface.c` reads (`texturemins`, `extents`, `texinfo`);
/// C's `mtexinfo_t *texinfo` becomes an owned `Option<MTexInfo>` here.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MSurface {
    pub texturemins: [i16; 2],
    pub extents: [i16; 2],
    pub texinfo: Option<MTexInfo>,
}

/// C name of [`MSurface`].
pub type msurface_t = MSurface;

/// Dedup stub of C `mnode_t` (common/com_model.h): only the fields
/// `pm_surface.c` reads. C's `mplane_t *plane` is an inline copy and
/// `children[2]` are arena indices into `Model::nodes`; a leaf child is
/// an arena node with `contents < 0`, mirroring the C leaf-as-node cast.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MNode {
    /// `0` for an internal node; negative for a leaf.
    pub contents: i32,
    pub plane: MPlane,
    pub children: [usize; 2],
    pub firstsurface: u16,
    pub numsurfaces: u16,
}

impl Default for MNode {
    fn default() -> Self {
        Self {
            contents: 0,
            plane: MPlane::default(),
            children: [0; 2],
            firstsurface: 0,
            numsurfaces: 0,
        }
    }
}

/// C name of [`MNode`].
pub type mnode_t = MNode;

/// Dedup stub of C `hull_t` (common/com_model.h): only `firstclipnode`
/// and `clip_mins` are read here (`hulls[0]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hull {
    pub firstclipnode: i32,
    pub clip_mins: vec3_t,
    pub clip_maxs: vec3_t,
}

impl Default for Hull {
    fn default() -> Self {
        Self {
            firstclipnode: 0,
            clip_mins: [0.0; 3],
            clip_maxs: [0.0; 3],
        }
    }
}

/// C name of [`Hull`].
pub type hull_t = Hull;

/// Dedup stub of C `model_t` (common/com_model.h): only `type`, `nodes`,
/// `surfaces` and `hulls[0]` are touched by `pm_surface.c`. `typ` is C's
/// `type` field.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub typ: ModType,
    pub nodes: Vec<MNode>,
    pub surfaces: Vec<MSurface>,
    pub hulls: Vec<Hull>,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            typ: ModType::Bad,
            nodes: Vec::new(),
            surfaces: Vec::new(),
            hulls: Vec::new(),
        }
    }
}

/// C name of [`Model`].
pub type model_t = Model;

/// Dedup stub of C `physent_t` (pm_shared/pm_defs.h): only `origin`,
/// `angles` and `model` are read here. C's `struct model_s *model`
/// becomes an owned `Option<Model>`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PhysEnt {
    pub origin: vec3_t,
    pub angles: vec3_t,
    pub model: Option<Model>,
}

/// C name of [`PhysEnt`].
pub type physent_t = PhysEnt;

// ---------------------------------------------------------------------------
// Vector / matrix helpers (from mathlib.h / matrixlib.c; dedup on integrate)
// ---------------------------------------------------------------------------

/// C `DotProduct(x, y)` — first three components only.
fn dot_product(a: vec3_t, b: vec3_t) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// C `VectorLerp(v1, lerp, v2, c)`.
fn vector_lerp(v1: vec3_t, lerp: f32, v2: vec3_t) -> vec3_t {
    [
        v1[0] + lerp * (v2[0] - v1[0]),
        v1[1] + lerp * (v2[1] - v1[1]),
        v1[2] + lerp * (v2[2] - v1[2]),
    ]
}

/// C `VectorIsNull(v)`.
fn vector_is_null(v: vec3_t) -> bool {
    v[0] == 0.0 && v[1] == 0.0 && v[2] == 0.0
}

fn sin_cos_deg(deg: f32) -> (f32, f32) {
    // C: SinCos(deg * (M_PI2 / 360.0f), &s, &c). Rust sin_cos returns (s, c).
    (deg * (M_PI2 / 360.0)).sin_cos()
}

/// Port of `Matrix4x4_CreateFromEntity` (engine/common/matrixlib.c:345),
/// non-vectorized branch; the `XASH_VECTORIZE_SINCOS` variant computes the
/// same sines/cosines. Branch order and row layout are exactly as in C.
pub fn Matrix4x4_CreateFromEntity(angles: vec3_t, origin: vec3_t, scale: f32) -> matrix4x4 {
    let mut out = [[0.0f32; 4]; 4];
    if angles[ROLL] != 0.0 {
        let (sy, cy) = sin_cos_deg(angles[YAW]);
        let (sp, cp) = sin_cos_deg(angles[PITCH]);
        let (sr, cr) = sin_cos_deg(angles[ROLL]);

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
        out[3][0] = 0.0;
        out[3][1] = 0.0;
        out[3][2] = 0.0;
        out[3][3] = 1.0;
    } else if angles[PITCH] != 0.0 {
        let (sy, cy) = sin_cos_deg(angles[YAW]);
        let (sp, cp) = sin_cos_deg(angles[PITCH]);

        out[0][0] = (cp * cy) * scale;
        out[0][1] = (-sy) * scale;
        out[0][2] = (sp * cy) * scale;
        out[0][3] = origin[0];
        out[1][0] = (cp * sy) * scale;
        out[1][1] = (cy) * scale;
        out[1][2] = (sp * sy) * scale;
        out[1][3] = origin[1];
        out[2][0] = (-sp) * scale;
        out[2][1] = 0.0;
        out[2][2] = (cp) * scale;
        out[2][3] = origin[2];
        out[3][0] = 0.0;
        out[3][1] = 0.0;
        out[3][2] = 0.0;
        out[3][3] = 1.0;
    } else if angles[YAW] != 0.0 {
        let (sy, cy) = sin_cos_deg(angles[YAW]);

        out[0][0] = (cy) * scale;
        out[0][1] = (-sy) * scale;
        out[0][2] = 0.0;
        out[0][3] = origin[0];
        out[1][0] = (sy) * scale;
        out[1][1] = (cy) * scale;
        out[1][2] = 0.0;
        out[1][3] = origin[1];
        out[2][0] = 0.0;
        out[2][1] = 0.0;
        out[2][2] = scale;
        out[2][3] = origin[2];
        out[3][0] = 0.0;
        out[3][1] = 0.0;
        out[3][2] = 0.0;
        out[3][3] = 1.0;
    } else {
        out[0][0] = scale;
        out[0][1] = 0.0;
        out[0][2] = 0.0;
        out[0][3] = origin[0];
        out[1][0] = 0.0;
        out[1][1] = scale;
        out[1][2] = 0.0;
        out[1][3] = origin[1];
        out[2][0] = 0.0;
        out[2][1] = 0.0;
        out[2][2] = scale;
        out[2][3] = origin[2];
        out[3][0] = 0.0;
        out[3][1] = 0.0;
        out[3][2] = 0.0;
        out[3][3] = 1.0;
    }
    out
}

/// Port of `Matrix4x4_VectorITransform` (engine/common/matrixlib.c:268):
/// subtract the matrix origin, then rotate by the transposed upper 3x3.
pub fn Matrix4x4_VectorITransform(m: &matrix4x4, v: vec3_t) -> vec3_t {
    let dir = [v[0] - m[0][3], v[1] - m[1][3], v[2] - m[2][3]];
    [
        dir[0] * m[0][0] + dir[1] * m[1][0] + dir[2] * m[2][0],
        dir[0] * m[0][1] + dir[1] * m[1][1] + dir[2] * m[2][1],
        dir[0] * m[0][2] + dir[1] * m[1][2] + dir[2] * m[2][2],
    ]
}

// ---------------------------------------------------------------------------
// pm_surface.c logic (real port)
// ---------------------------------------------------------------------------

/// Port of `PM_RecursiveSurfCheck` (pm_surface.c:26).
///
/// `node` is an index into `model.nodes`; the return value is an index
/// into `model.surfaces` (C returns `msurface_t *`, `None` ↔ `NULL`).
/// Surfaces whose `texinfo` is `None` are skipped (C would dereference a
/// null pointer); out-of-range surface slots are likewise skipped.
pub fn PM_RecursiveSurfCheck(model: &Model, node: usize, p1: vec3_t, p2: vec3_t) -> Option<usize> {
    let node = model.nodes[node];
    if node.contents < 0 {
        return None;
    }

    let plane = node.plane;
    let t1 = plane.plane_diff(p1);
    let t2 = plane.plane_diff(p2);

    if t1 >= 0.0 && t2 >= 0.0 {
        return PM_RecursiveSurfCheck(model, node.children[0], p1, p2);
    }
    if t1 < 0.0 && t2 < 0.0 {
        return PM_RecursiveSurfCheck(model, node.children[1], p1, p2);
    }

    let mut frac = t1 / (t1 - t2);
    if frac < 0.0 {
        frac = 0.0;
    }
    if frac > 1.0 {
        frac = 1.0;
    }

    let mid = vector_lerp(p1, frac, p2);
    let side: usize = if t1 < 0.0 { 1 } else { 0 };

    // now this is weird. (C comment preserved)
    let surf = PM_RecursiveSurfCheck(model, node.children[side], p1, mid);

    if surf.is_some() || (t1 >= 0.0 && t2 >= 0.0) || (t1 < 0.0 && t2 < 0.0) {
        return surf;
    }

    // surf = model->surfaces + node->firstsurface;
    for i in 0..usize::from(node.numsurfaces) {
        let surf_idx = node.firstsurface as usize + i;
        let Some(surf) = model.surfaces.get(surf_idx) else {
            continue;
        };
        let Some(texinfo) = surf.texinfo.as_ref() else {
            continue;
        };
        // C: (int)(DotProduct(mid, texinfo->vecs[0]) + vecs[0][3]);
        // DotProduct reads only xyz of the vec4; `as i32` truncates toward
        // zero exactly like the C cast.
        let ds = (dot_product(
            mid,
            [texinfo.vecs[0][0], texinfo.vecs[0][1], texinfo.vecs[0][2]],
        ) + texinfo.vecs[0][3]) as i32;
        let dt = (dot_product(
            mid,
            [texinfo.vecs[1][0], texinfo.vecs[1][1], texinfo.vecs[1][2]],
        ) + texinfo.vecs[1][3]) as i32;

        if ds >= i32::from(surf.texturemins[0]) && dt >= i32::from(surf.texturemins[1]) {
            let s = ds - i32::from(surf.texturemins[0]);
            let t = dt - i32::from(surf.texturemins[1]);

            if s <= i32::from(surf.extents[0]) && t <= i32::from(surf.extents[1]) {
                return Some(surf_idx);
            }
        }
    }

    PM_RecursiveSurfCheck(model, node.children[side ^ 1], mid, p2)
}

/// Shared body of C `PM_TraceSurface` / `PM_TraceTexture` (the C file
/// duplicates this transform verbatim in both functions).
/// Returns the hit surface index into `pe.model.surfaces`.
fn trace_surface(pe: &PhysEnt, start: vec3_t, end: vec3_t) -> Option<usize> {
    let bmodel = pe.model.as_ref()?;
    if bmodel.typ != ModType::Brush {
        return None;
    }

    let hull = bmodel.hulls.first()?;
    // C: VectorSubtract(hull->clip_mins, vec3_origin, offset);
    //    VectorAdd(offset, pe->origin, offset);
    let offset = [
        hull.clip_mins[0] + pe.origin[0],
        hull.clip_mins[1] + pe.origin[1],
        hull.clip_mins[2] + pe.origin[2],
    ];

    let mut start_l = [
        start[0] - offset[0],
        start[1] - offset[1],
        start[2] - offset[2],
    ];
    let mut end_l = [end[0] - offset[0], end[1] - offset[1], end[2] - offset[2]];

    // rotate start and end into the model's frame of reference
    if !vector_is_null(pe.angles) {
        let matrix = Matrix4x4_CreateFromEntity(pe.angles, offset, 1.0);
        // C quirk preserved: Matrix4x4_VectorITransform(matrix, start, ...)
        // uses the original `start`/`end`, overwriting start_l/end_l.
        start_l = Matrix4x4_VectorITransform(&matrix, start);
        end_l = Matrix4x4_VectorITransform(&matrix, end);
    }

    let first = usize::try_from(hull.firstclipnode).ok()?;
    if first >= bmodel.nodes.len() {
        return None;
    }

    PM_RecursiveSurfCheck(bmodel, first, start_l, end_l)
}

/// Port of `PM_TraceSurface` (pm_surface.c:101). Returns a surface index
/// into `pe.model.surfaces` (C returns `msurface_t *`, `None` ↔ `NULL`).
/// Assumes `pe` is valid, as in C.
pub fn PM_TraceSurface(pe: &PhysEnt, start: vec3_t, end: vec3_t) -> Option<usize> {
    trace_surface(pe, start, end)
}

/// Port of `PM_TraceTexture` (pm_surface.c:140). Returns the hit surface's
/// texture name (C returns `surf->texinfo->texture->name`, up to its NUL),
/// or `None` for NULL / null texinfo / null texture.
pub fn PM_TraceTexture<'a>(pe: &'a PhysEnt, start: vec3_t, end: vec3_t) -> Option<&'a str> {
    let surf_idx = trace_surface(pe, start, end)?;
    let bmodel = pe.model.as_ref()?;
    let surf = bmodel.surfaces.get(surf_idx)?;
    let texinfo = surf.texinfo.as_ref()?;
    let texture = texinfo.texture.as_ref()?;
    Some(texture.name_str())
}
