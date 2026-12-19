//! Port of `xash3d/engine/server/sv_world.c` (1735 lines) — server world
//! queries: BSP hull tracing (`SV_RecursiveHullCheck`), point contents,
//! area-node tree (entity linking / touch / water / clip-to-links),
//! `SV_Move`/`SV_MoveNoEnts`/`SV_MoveToss`, hull selection, trace
//! surface/texture, and lightstyle / light-point sampling.
//!
//! Model/engine dependencies are represented by local minimal structs
//! marked `// dedup:` (they mirror `com_model.h` / `const.h` / `world.h` /
//! `edict.h` / `lightstyle.h` layouts where used). The tree walk,
//! point-contents and trace math are real ports.
//!
//! C intrusive linked lists (`link_t` in `areanode_t` / `edict_t.area`)
//! become `Vec<usize>` id lists in `AreaNode`; C `mnode_t*`/`mleaf_t*`
//! child pointers become the `NodeChild` enum. Reverse linked-touch
//! callbacks (`pfnTouch`, `pfnShouldCollide`, `SV_TriggerTouch`,
//! `ClipMoveToEntity`, `Mod_HullForStudio`) go through the [`Hooks`]
//! trait; the default [`NoHooks`] keeps the built-in behaviour and
//! records touches in `SvWorld::touched` instead of calling game DLLs.
//! `Host_MapDesignError`/`Host_Error` diagnostics are recorded in
//! `SvWorld::errors` (bad hull node returns `false` instead of aborting).

// ===========================================================================
// Constants (dedup: const.h / world.h / bspfile.h / mod_local.h / protocol.h)
// ===========================================================================

pub const CONTENTS_EMPTY: i32 = -1;
pub const CONTENTS_SOLID: i32 = -2;
pub const CONTENTS_WATER: i32 = -3;
pub const CONTENTS_SLIME: i32 = -4;
pub const CONTENTS_LAVA: i32 = -5;
pub const CONTENTS_SKY: i32 = -6;
pub const CONTENTS_ORIGIN: i32 = -7;
pub const CONTENTS_CLIP: i32 = -8;
pub const CONTENTS_CURRENT_0: i32 = -9;
pub const CONTENTS_CURRENT_90: i32 = -10;
pub const CONTENTS_CURRENT_180: i32 = -11;
pub const CONTENTS_CURRENT_270: i32 = -12;
pub const CONTENTS_CURRENT_UP: i32 = -13;
pub const CONTENTS_CURRENT_DOWN: i32 = -14;
pub const CONTENTS_TRANSLUCENT: i32 = -15;
pub const CONTENTS_LADDER: i32 = -16;
pub const CONTENTS_NONE: i32 = 0;

pub const SOLID_NOT: i32 = 0;
pub const SOLID_TRIGGER: i32 = 1;
pub const SOLID_BBOX: i32 = 2;
pub const SOLID_SLIDEBOX: i32 = 3;
pub const SOLID_BSP: i32 = 4;
pub const SOLID_CUSTOM: i32 = 5;

pub const MOVETYPE_NONE: i32 = 0;
pub const MOVETYPE_WALK: i32 = 3;
pub const MOVETYPE_STEP: i32 = 4;
pub const MOVETYPE_FLY: i32 = 5;
pub const MOVETYPE_TOSS: i32 = 6;
pub const MOVETYPE_PUSH: i32 = 7;
pub const MOVETYPE_FLYMISSILE: i32 = 9;
pub const MOVETYPE_FOLLOW: i32 = 12;
pub const MOVETYPE_PUSHSTEP: i32 = 13;

pub const MOVE_NORMAL: i32 = 0;
pub const MOVE_NOMONSTERS: i32 = 1;
pub const MOVE_MISSILE: i32 = 2;
pub const FMOVE_IGNORE_GLASS: i32 = 0x100;
pub const FMOVE_SIMPLEBOX: i32 = 0x200;

pub const FL_CLIENT: u32 = 1 << 3;
pub const FL_MONSTER: u32 = 1 << 5;
pub const FL_FAKECLIENT: u32 = 1 << 13;
pub const FL_DUCKING: u32 = 1 << 14;
pub const FL_MONSTERCLIP: u32 = 1 << 23;
pub const FL_WORLDBRUSH: u32 = 1 << 25;

pub const EF_INVLIGHT: i32 = 16;
pub const EF_FULLBRIGHT: i32 = 1 << 27;

pub const MODEL_HAS_ORIGIN: i32 = 1 << 1; // BIT(1), mod_local.h
pub const MODEL_LIQUID: i32 = 1 << 2; // BIT(2)
pub const STUDIO_TRACE_HITBOX: i32 = 0x0200; // studio.h

pub const DIST_EPSILON: f32 = 1.0 / 32.0; // mod_local.h
pub const MAX_MAP_HULLS: usize = 4; // bspfile.h
pub const MAX_ENT_LEAFS: usize = 48; // edict.h
pub const AREA_NODES: usize = 32; // world.h
pub const AREA_DEPTH: i32 = 4;
pub const MAX_LIGHTSTYLES: usize = 256; // protocol.h
pub const MAXLIGHTMAPS: usize = 4; // com_model.h (LM_STYLES)
pub const SURF_DRAWTILED: i32 = 1 << 5; // bspfile.h BIT(5)
pub const FTRACE_SIMPLEBOX: u32 = 1 << 0; // const.h
pub const PITCH: usize = 0;
pub const YAW: usize = 1;
pub const ROLL: usize = 2;
pub const K_RENDER_NORMAL: i32 = 0;

/// `check_angles(x)` from world.h: exact multiples of 90 (not 0).
pub fn check_angles(x: f32) -> bool {
    let v = x as i32;
    v == 90 || v == 180 || v == 270 || v == -90 || v == -180 || v == -270
}

// ===========================================================================
// Small vec3 / bounds helpers (dedup: mathlib.h)
// ===========================================================================

pub type Vec3 = [f32; 3];
pub const VEC3_ORIGIN: Vec3 = [0.0, 0.0, 0.0];

pub fn vsub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn vadd(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn vscale(a: Vec3, s: f32) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn vec_is_null(a: Vec3) -> bool {
    a[0] == 0.0 && a[1] == 0.0 && a[2] == 0.0
}
pub fn vector_avg(a: Vec3) -> f32 {
    (a[0] + a[1] + a[2]) / 3.0
}
pub fn vector_lerp(a: Vec3, frac: f32, b: Vec3) -> Vec3 {
    [
        a[0] + (b[0] - a[0]) * frac,
        a[1] + (b[1] - a[1]) * frac,
        a[2] + (b[2] - a[2]) * frac,
    ]
}
pub fn bounds_intersect(a_min: Vec3, a_max: Vec3, b_min: Vec3, b_max: Vec3) -> bool {
    a_min[0] <= b_max[0]
        && a_min[1] <= b_max[1]
        && a_min[2] <= b_max[2]
        && b_min[0] <= a_max[0]
        && b_min[1] <= a_max[1]
        && b_min[2] <= a_max[2]
}

// ===========================================================================
// Local minimal BSP/model/edict structs (dedup)
// ===========================================================================

/// dedup: `mplane_t` (com_model.h).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Plane {
    pub normal: Vec3,
    pub dist: f32,
    pub r#type: u8,
    pub signbits: u8,
}

impl Plane {
    /// `PlaneDiff(p, plane)`.
    pub fn diff(&self, p: Vec3) -> f32 {
        dot(self.normal, p) - self.dist
    }
}

/// dedup: `dclipnode_t` (bspfile.h).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClipNode {
    pub planenum: i32,
    pub children: [i32; 2],
}

/// dedup: `hull_t` (com_model.h). Owned planes/clipnodes instead of pointers.
#[derive(Clone, Debug, Default)]
pub struct Hull {
    pub clipnodes: Vec<ClipNode>,
    pub planes: Vec<Plane>,
    pub firstclipnode: i32,
    pub lastclipnode: i32,
    pub clip_mins: Vec3,
    pub clip_maxs: Vec3,
}

/// dedup: `modtype_t` (com_model.h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum ModType {
    Bad = -1,
    Brush = 0,
    Sprite = 1,
    Alias = 2,
    Studio = 3,
}

/// dedup: `trace_t.plane_t` + `trace_t` (const.h). `ent` is an edict id.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trace {
    pub allsolid: bool,
    pub startsolid: bool,
    pub inopen: bool,
    pub inwater: bool,
    pub fraction: f32,
    pub endpos: Vec3,
    pub plane_normal: Vec3,
    pub plane_dist: f32,
    pub ent: Option<usize>,
    pub hitgroup: i32,
}

impl Default for Trace {
    fn default() -> Self {
        // C callers Q_memset() then set fraction/allsolid as needed.
        Trace {
            allsolid: false,
            startsolid: false,
            inopen: false,
            inwater: false,
            fraction: 0.0,
            endpos: VEC3_ORIGIN,
            plane_normal: VEC3_ORIGIN,
            plane_dist: 0.0,
            ent: None,
            hitgroup: 0,
        }
    }
}

/// dedup: `mstudioseqdesc_t` blend fields (studio.h).
#[derive(Clone, Copy, Debug, Default)]
pub struct SeqDesc {
    pub blendstart: [f32; 2],
    pub blendend: [f32; 2],
}

/// dedup: `texture_t.name` carrier.
#[derive(Clone, Debug, Default)]
pub struct TexInfo {
    pub vecs: [[f32; 4]; 2],
    pub texture_name: Option<String>,
}

/// dedup: `msurface_t` lighting fields (com_model.h).
#[derive(Clone, Debug, Default)]
pub struct Surface {
    pub flags: i32,
    pub texinfo: Option<TexInfo>,
    pub texturemins: [i16; 2],
    pub extents: [i16; 2],
    pub styles: [u8; MAXLIGHTMAPS],
    pub samples: Vec<Color24>,
}

/// dedup: `color24` (const.h).
#[derive(Clone, Copy, Debug, Default)]
pub struct Color24 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// Child of a brush BSP node: node index, leaf index (leafs[0] = solid
/// dummy, mirroring C where `leafnum = leaf - leafs - 1`), or explicit
/// contents leaf.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeChild {
    Node(usize),
    Leaf(usize),
}

/// dedup: `mnode_t` (com_model.h) with indices instead of pointers.
#[derive(Clone, Debug)]
pub struct BspNode {
    pub contents: i32, // 0 for a real node
    pub plane_idx: usize,
    pub children: [NodeChild; 2],
    pub firstsurface: u16,
    pub numsurfaces: u16,
}

/// dedup: the visual BSP tree of a brush `model_t`.
#[derive(Clone, Debug, Default)]
pub struct BspTree {
    pub nodes: Vec<BspNode>,
    pub leafs: Vec<i32>, // contents per leaf; leafs[0] is the solid dummy
    pub planes: Vec<Plane>,
}

/// dedup: `model_t` (com_model.h), fields used by sv_world.c only.
#[derive(Clone, Debug, Default)]
pub struct Model {
    pub mod_type: ModType,
    pub flags: i32,
    pub hulls: Vec<Hull>, // MAX_MAP_HULLS entries
    pub mins: Vec3,
    pub maxs: Vec3,
    pub has_lightdata: bool,
    pub tree: BspTree,
    pub surfaces: Vec<Surface>,
    pub seqdescs: Vec<SeqDesc>,
}

impl Default for ModType {
    fn default() -> Self {
        ModType::Bad
    }
}

/// dedup: `edict_t` + its `entvars_t v` fields used by sv_world.c.
/// `area_node` replaces the intrusive `area` link (Some = linked in).
/// `id` is the index into `SvWorld::edicts`; id 0 is the world ent.
#[derive(Clone, Debug)]
pub struct Edict {
    pub id: usize,
    pub free: bool,
    // entvars_t v:
    pub solid: i32,
    pub movetype: i32,
    pub modelindex: i32,
    pub origin: Vec3,
    pub angles: Vec3,
    pub velocity: Vec3,
    pub avelocity: Vec3,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub absmin: Vec3,
    pub absmax: Vec3,
    pub flags: u32,
    pub groupinfo: i32,
    pub skin: i32,
    pub effects: i32,
    pub owner: Option<usize>,
    pub aiment: Option<usize>,
    pub sequence: i32,
    pub frame: i32,
    pub controller: [u8; 4],
    pub blending: [u8; 2],
    pub gravity: f32,
    pub rendermode: i32,
    pub light_level: i32,
    // edict_t itself:
    pub headnode: i32,
    pub num_leafs: i32,
    pub leafnums: [i16; MAX_ENT_LEAFS],
    pub area_node: Option<usize>,
}

impl Default for Edict {
    fn default() -> Self {
        Edict {
            id: 0,
            free: true,
            solid: SOLID_NOT,
            movetype: MOVETYPE_NONE,
            modelindex: 0,
            origin: VEC3_ORIGIN,
            angles: VEC3_ORIGIN,
            velocity: VEC3_ORIGIN,
            avelocity: VEC3_ORIGIN,
            mins: VEC3_ORIGIN,
            maxs: VEC3_ORIGIN,
            absmin: VEC3_ORIGIN,
            absmax: VEC3_ORIGIN,
            flags: 0,
            groupinfo: 0,
            skin: 0,
            effects: 0,
            owner: None,
            aiment: None,
            sequence: 0,
            frame: 0,
            controller: [0; 4],
            blending: [0; 2],
            gravity: 0.0,
            rendermode: K_RENDER_NORMAL,
            light_level: 0,
            headnode: -1,
            num_leafs: 0,
            leafnums: [-1; MAX_ENT_LEAFS],
            area_node: None,
        }
    }
}

impl Edict {
    pub fn size(&self) -> Vec3 {
        vsub(self.maxs, self.mins)
    }
    pub fn is_valid(&self) -> bool {
        !self.free
    }
}

/// dedup: `areanode_t` (physint.h) + `link_t` id lists.
#[derive(Clone, Debug, Default)]
pub struct AreaNode {
    pub axis: i32, // -1 leaf of the area tree
    pub dist: f32,
    pub children: [Option<usize>; 2],
    pub trigger_edicts: Vec<usize>,
    pub solid_edicts: Vec<usize>,
    pub water_edicts: Vec<usize>,
}

/// dedup: `lightstyle_t` (lightstyle.h). `pattern` keeps the C char buffer
/// semantics as bytes; `pattern_str` is the NUL-terminated view.
#[derive(Clone, Debug)]
pub struct LightStyle {
    pub pattern: [u8; 256],
    pub map: [f32; 256],
    pub length: i32,
    pub value: f32,
    pub time: f32,
}

impl Default for LightStyle {
    fn default() -> Self {
        LightStyle {
            pattern: [0; 256],
            map: [0.0; 256],
            length: 0,
            value: 256.0,
            time: 0.0,
        }
    }
}

impl LightStyle {
    pub fn pattern_str(&self) -> String {
        let end = self
            .pattern
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(self.pattern.len());
        String::from_utf8_lossy(&self.pattern[..end]).into_owned()
    }
}

/// Recorded `svc_lightstyle` reliable-datagram write (stub for BF_*).
#[derive(Clone, Debug)]
pub struct LightStyleMsg {
    pub style: u8,
    pub pattern: String,
    pub time: f32,
}

// ===========================================================================
// Matrix helpers (dedup: matrixlib.c — CreateFromEntity / ITransform /
// TransformPositivePlane / Invert_Simple, used for rotating BSPs)
// ===========================================================================

pub type Mat4 = [[f32; 4]; 4];

/// Port of `Matrix4x4_CreateFromEntity` (scale always 1.0 in sv_world.c).
pub fn matrix_create_from_entity(angles: Vec3, origin: Vec3, scale: f32) -> Mat4 {
    let mut out: Mat4 = [[0.0; 4]; 4];
    let deg = std::f32::consts::PI * 2.0 / 360.0;
    if angles[ROLL] != 0.0 {
        let (sy, cy) = (angles[YAW] * deg).sin_cos();
        let (sp, cp) = (angles[PITCH] * deg).sin_cos();
        let (sr, cr) = (angles[ROLL] * deg).sin_cos();
        out[0] = [(cp * cy) * scale, (sr * sp * cy + cr * -sy) * scale, (cr * sp * cy + -sr * -sy) * scale, origin[0]];
        out[1] = [(cp * sy) * scale, (sr * sp * sy + cr * cy) * scale, (cr * sp * sy + -sr * cy) * scale, origin[1]];
        out[2] = [(-sp) * scale, (sr * cp) * scale, (cr * cp) * scale, origin[2]];
    } else if angles[PITCH] != 0.0 {
        let (sy, cy) = (angles[YAW] * deg).sin_cos();
        let (sp, cp) = (angles[PITCH] * deg).sin_cos();
        out[0] = [(cp * cy) * scale, (-sy) * scale, (sp * cy) * scale, origin[0]];
        out[1] = [(cp * sy) * scale, cy * scale, (sp * sy) * scale, origin[1]];
        out[2] = [(-sp) * scale, 0.0, cp * scale, origin[2]];
    } else if angles[YAW] != 0.0 {
        let (sy, cy) = (angles[YAW] * deg).sin_cos();
        out[0] = [cy * scale, (-sy) * scale, 0.0, origin[0]];
        out[1] = [sy * scale, cy * scale, 0.0, origin[1]];
        out[2] = [0.0, 0.0, scale, origin[2]];
    } else {
        out[0] = [scale, 0.0, 0.0, origin[0]];
        out[1] = [0.0, scale, 0.0, origin[1]];
        out[2] = [0.0, 0.0, scale, origin[2]];
    }
    out[3] = [0.0, 0.0, 0.0, 1.0];
    out
}

/// Port of `Matrix4x4_VectorITransform`.
pub fn matrix_vector_itransform(m: &Mat4, v: Vec3) -> Vec3 {
    let dir = [v[0] - m[0][3], v[1] - m[1][3], v[2] - m[2][3]];
    [
        dir[0] * m[0][0] + dir[1] * m[1][0] + dir[2] * m[2][0],
        dir[0] * m[0][1] + dir[1] * m[1][1] + dir[2] * m[2][1],
        dir[0] * m[0][2] + dir[1] * m[1][2] + dir[2] * m[2][2],
    ]
}

/// Port of `Matrix4x4_TransformPositivePlane`.
pub fn matrix_transform_positive_plane(m: &Mat4, normal: Vec3, d: f32) -> (Vec3, f32) {
    let scale = (m[0][0] * m[0][0] + m[0][1] * m[0][1] + m[0][2] * m[0][2]).sqrt();
    let iscale = 1.0 / scale;
    let out = [
        (normal[0] * m[0][0] + normal[1] * m[0][1] + normal[2] * m[0][2]) * iscale,
        (normal[0] * m[1][0] + normal[1] * m[1][1] + normal[2] * m[1][2]) * iscale,
        (normal[0] * m[2][0] + normal[1] * m[2][1] + normal[2] * m[2][2]) * iscale,
    ];
    let dist = d * scale + (out[0] * m[0][3] + out[1] * m[1][3] + out[2] * m[2][3]);
    (out, dist)
}

/// Port of `Matrix3x4_Invert_Simple` applied to a Mat4 (uniform scale only).
pub fn matrix_invert_simple(m: &Mat4) -> Mat4 {
    let scale =
        1.0 / (m[0][0] * m[0][0] + m[0][1] * m[0][1] + m[0][2] * m[0][2]);
    let mut out: Mat4 = [[0.0; 4]; 4];
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] = m[j][i] * scale;
        }
    }
    for i in 0..3 {
        out[i][3] = -(m[0][3] * out[i][0] + m[1][3] * out[i][1] + m[2][3] * out[i][2]);
    }
    out[3] = [0.0, 0.0, 0.0, 1.0];
    out
}

// ===========================================================================
// dedup: world.c helpers used by sv_world.c (MoveBounds/CombineTraces/
// TransformAABB/RankForContents/BoxOnPlaneSide) and pm_trace.c
// (PM_HullPointContents). Real math, local copies.
// ===========================================================================

/// Port of `World_MoveBounds`.
pub fn world_move_bounds(start: Vec3, mins: Vec3, maxs: Vec3, end: Vec3) -> (Vec3, Vec3) {
    let mut boxmins = VEC3_ORIGIN;
    let mut boxmaxs = VEC3_ORIGIN;
    for i in 0..3 {
        if end[i] > start[i] {
            boxmins[i] = start[i] + mins[i] - 1.0;
            boxmaxs[i] = end[i] + maxs[i] + 1.0;
        } else {
            boxmins[i] = end[i] + mins[i] - 1.0;
            boxmaxs[i] = start[i] + maxs[i] + 1.0;
        }
    }
    (boxmins, boxmaxs)
}

/// Port of `World_CombineTraces`. `touch` is set into `trace.ent` on win.
pub fn world_combine_traces(cliptrace: &mut Trace, trace: &Trace, touch: usize) -> Trace {
    if trace.allsolid || trace.startsolid || trace.fraction < cliptrace.fraction {
        let mut t = *trace;
        t.ent = Some(touch);
        if cliptrace.startsolid {
            *cliptrace = t;
            cliptrace.startsolid = true;
        } else {
            *cliptrace = t;
        }
    }
    *cliptrace
}

/// Port of `World_TransformAABB` (error case returns cleared bounds).
pub fn world_transform_aabb(
    transform: &Mat4,
    mins: Vec3,
    maxs: Vec3,
) -> (Vec3, Vec3) {
    let it = matrix_invert_simple(transform);
    let mut outmins = [f32::MAX; 3];
    let mut outmaxs = [f32::MIN; 3];
    for i in 0..8 {
        let p1 = [
            if i & 1 != 0 { mins[0] } else { maxs[0] },
            if i & 2 != 0 { mins[1] } else { maxs[1] },
            if i & 4 != 0 { mins[2] } else { maxs[2] },
        ];
        let p2 = [
            dot(p1, [it[0][0], it[0][1], it[0][2]]),
            dot(p1, [it[1][0], it[1][1], it[1][2]]),
            dot(p1, [it[2][0], it[2][1], it[2][2]]),
        ];
        for j in 0..3 {
            if p2[j] < outmins[j] {
                outmins[j] = p2[j];
            }
            if p2[j] > outmaxs[j] {
                outmaxs[j] = p2[j];
            }
        }
    }
    for i in 0..3 {
        if outmins[i] > outmaxs[i] {
            return (VEC3_ORIGIN, VEC3_ORIGIN);
        }
    }
    (outmins, outmaxs)
}

/// Port of `RankForContents`.
pub fn rank_for_contents(contents: i32) -> i32 {
    match contents {
        CONTENTS_EMPTY => 0,
        CONTENTS_WATER => 1,
        CONTENTS_TRANSLUCENT => 2,
        CONTENTS_CURRENT_0 => 3,
        CONTENTS_CURRENT_90 => 4,
        CONTENTS_CURRENT_180 => 5,
        CONTENTS_CURRENT_270 => 6,
        CONTENTS_CURRENT_UP => 7,
        CONTENTS_CURRENT_DOWN => 8,
        CONTENTS_SLIME => 9,
        CONTENTS_LAVA => 10,
        CONTENTS_SKY => 11,
        CONTENTS_SOLID => 12,
        _ => 13,
    }
}

/// Port of `BoxOnPlaneSide` (general case, type >= 3).
pub fn box_on_plane_side(emins: Vec3, emaxs: Vec3, p: &Plane) -> i32 {
    let n = p.normal;
    let (dist1, dist2) = match p.signbits {
        0 => (
            n[0] * emaxs[0] + n[1] * emaxs[1] + n[2] * emaxs[2],
            n[0] * emins[0] + n[1] * emins[1] + n[2] * emins[2],
        ),
        1 => (
            n[0] * emins[0] + n[1] * emaxs[1] + n[2] * emaxs[2],
            n[0] * emaxs[0] + n[1] * emins[1] + n[2] * emins[2],
        ),
        2 => (
            n[0] * emaxs[0] + n[1] * emins[1] + n[2] * emaxs[2],
            n[0] * emins[0] + n[1] * emaxs[1] + n[2] * emins[2],
        ),
        3 => (
            n[0] * emins[0] + n[1] * emins[1] + n[2] * emaxs[2],
            n[0] * emaxs[0] + n[1] * emaxs[1] + n[2] * emins[2],
        ),
        4 => (
            n[0] * emaxs[0] + n[1] * emaxs[1] + n[2] * emins[2],
            n[0] * emins[0] + n[1] * emins[1] + n[2] * emaxs[2],
        ),
        5 => (
            n[0] * emins[0] + n[1] * emaxs[1] + n[2] * emins[2],
            n[0] * emaxs[0] + n[1] * emins[1] + n[2] * emaxs[2],
        ),
        6 => (
            n[0] * emins[0] + n[1] * emins[1] + n[2] * emaxs[2],
            n[0] * emaxs[0] + n[1] * emaxs[1] + n[2] * emins[2],
        ),
        7 => (
            n[0] * emins[0] + n[1] * emins[1] + n[2] * emaxs[2],
            n[0] * emaxs[0] + n[1] * emaxs[1] + n[2] * emins[2],
        ),
        _ => (0.0, 0.0),
    };
    let mut sides = 0;
    if dist1 >= p.dist {
        sides = 1;
    }
    if dist2 < p.dist {
        sides |= 2;
    }
    sides
}

/// Port of the `BOX_ON_PLANE_SIDE` macro (world.h).
pub fn box_on_plane_side_macro(emins: Vec3, emaxs: Vec3, p: &Plane) -> i32 {
    if p.r#type < 3 {
        let t = p.r#type as usize;
        if p.dist <= emins[t] {
            1
        } else if p.dist >= emaxs[t] {
            2
        } else {
            3
        }
    } else {
        box_on_plane_side(emins, emaxs, p)
    }
}

/// Port of `PM_HullPointContents` (pm_trace.c): walk clipnodes by plane
/// sign until a negative contents value. `num` are clipnode indices;
/// negative values are contents codes.
pub fn pm_hull_point_contents(hull: Option<&Hull>, mut num: i32, p: Vec3) -> i32 {
    let hull = match hull {
        None => return CONTENTS_NONE,
        Some(h) => h,
    };
    if hull.planes.is_empty() {
        return CONTENTS_NONE; // phantom bmodel
    }
    while num >= 0 {
        let node = &hull.clipnodes[num as usize];
        let plane = &hull.planes[node.planenum as usize];
        let side = if plane.diff(p) < 0.0 { 1 } else { 0 };
        num = node.children[side];
    }
    num
}

// ===========================================================================
// Box hull (SV_InitBoxHull / SV_HullForBox)
// ===========================================================================

/// Port of `SV_InitBoxHull`: six axis planes, clipnodes chained 0..5,
/// empty on the near side, solid past the last node.
pub fn init_box_hull() -> Hull {
    let mut hull = Hull {
        firstclipnode: 0,
        lastclipnode: 5,
        ..Default::default()
    };
    for i in 0..6usize {
        let side = i & 1;
        let mut children = [0i32; 2];
        children[side] = CONTENTS_EMPTY;
        children[side ^ 1] = if i != 5 {
            (i + 1) as i32
        } else {
            CONTENTS_SOLID
        };
        hull.clipnodes.push(ClipNode {
            planenum: i as i32,
            children,
        });
        let mut plane = Plane::default();
        plane.r#type = (i >> 1) as u8;
        plane.normal[i >> 1] = 1.0;
        plane.signbits = 0;
        hull.planes.push(plane);
    }
    hull
}

/// Port of `SV_HullForBox`. C mutates the shared static `box_hull` plane
/// dists and returns a pointer to it; here a snapshot clone is returned
/// (callers must not expect the C aliasing behaviour).
pub fn hull_for_box(mins: Vec3, maxs: Vec3) -> Hull {
    let mut hull = init_box_hull();
    hull.planes[0].dist = maxs[0];
    hull.planes[1].dist = mins[0];
    hull.planes[2].dist = maxs[1];
    hull.planes[3].dist = mins[1];
    hull.planes[4].dist = maxs[2];
    hull.planes[5].dist = mins[2];
    hull
}

/// Port of `SV_StudioPlayerBlend`.
pub fn studio_player_blend(seq: &SeqDesc, blend: &mut i32, pitch: &mut f32) {
    *blend = (*pitch * 3.0) as i32;
    if *blend < seq.blendstart[0] as i32 {
        *pitch -= seq.blendstart[0] / 3.0;
        *blend = 0;
    } else if *blend > seq.blendend[0] as i32 {
        *pitch -= seq.blendend[0] / 3.0;
        *blend = 255;
    } else {
        if seq.blendend[0] - seq.blendstart[0] < 0.1 {
            *blend = 127;
        } else {
            *blend = (255.0 * (*blend as f32 - seq.blendstart[0])
                / (seq.blendend[0] - seq.blendstart[0])) as i32;
        }
        *pitch = 0.0;
    }
}

// ===========================================================================
// Hull selection (SV_HullAutoSelect / SV_HullForBsp / SV_HullForEntity)
// ===========================================================================

/// Port of `SV_HullAutoSelect`. Returns (hull_number, offset).
/// `hull_sizes` is `world.hull_sizes` (dedup: mod_local.h world struct).
pub fn hull_auto_select(
    model: &Model,
    hull_sizes: &[[f32; 3]; MAX_MAP_HULLS],
    mins: Vec3,
    size: Vec3,
) -> (usize, Vec3) {
    let mut lastdiff = 999.0f32;
    let mut hull_number = 0usize;
    for i in 0..MAX_MAP_HULLS {
        let mut curdiff = vector_avg(size).floor() - vector_avg(hull_sizes[i]).floor();
        curdiff = curdiff.abs();
        if curdiff < lastdiff {
            hull_number = i;
            lastdiff = curdiff;
        }
    }
    let hull = &model.hulls[hull_number];
    let offset = if hull_number == 0 {
        hull.clip_mins
    } else {
        vsub(hull.clip_mins, mins)
    };
    (hull_number, offset)
}

/// Port of the hull-choice part of `SV_HullForBsp` (model already checked
/// brush by the caller). Returns (hull_number, offset_without_origin);
/// caller adds `ent.origin` as C does at the end.
/// `quakehulls`: 1 = Quake style, 2 = auto-select, else Half-Life style.
pub fn hull_for_bsp_select(
    model: &Model,
    hull_sizes: &[[f32; 3]; MAX_MAP_HULLS],
    quakehulls: i32,
    ent_solid: i32,
    mins: Vec3,
    maxs: Vec3,
) -> (usize, Vec3) {
    let size = vsub(maxs, mins);
    if quakehulls == 1 {
        let hn = if size[0] < 3.0 || (model.flags & MODEL_LIQUID != 0 && ent_solid != SOLID_TRIGGER) {
            0
        } else if size[0] <= 32.0 {
            1
        } else {
            2
        };
        (hn, vsub(model.hulls[hn].clip_mins, mins))
    } else if quakehulls == 2 {
        hull_auto_select(model, hull_sizes, mins, size)
    } else if size[0] <= 8.0
        || (model.flags & MODEL_LIQUID != 0 && ent_solid != SOLID_TRIGGER)
    {
        (0, model.hulls[0].clip_mins)
    } else {
        let hn = if size[0] <= 36.0 {
            if size[2] <= 36.0 {
                3
            } else {
                1
            }
        } else {
            2
        };
        (hn, vsub(model.hulls[hn].clip_mins, mins))
    }
}

// ===========================================================================
// Hooks (game DLL / mod_studio callbacks — stubbed by default)
// ===========================================================================

/// External callbacks used by sv_world.c. Default impl = NoHooks below.
pub trait Hooks {
    /// `SV_TriggerTouch` override: None = use built-in checks (C default),
    /// Some(false) = skip this touch.
    fn trigger_touch(&mut self, _ent: usize, _touch: usize) -> Option<bool> {
        None
    }
    /// Game DLL `pfnTouch(touch, ent)`; touches are also recorded in
    /// `SvWorld::touched`.
    fn on_touch(&mut self, _touch: usize, _ent: usize) {}
    /// `pfnShouldCollide(touch, pass)`; default true.
    fn should_collide(&mut self, _touch: usize, _pass: usize) -> bool {
        true
    }
    /// Custom physics `ClipMoveToEntity`: None = not installed (trace
    /// stays allsolid=false, fraction=1 as in C).
    fn custom_clip(
        &mut self,
        _ent: usize,
        _start: Vec3,
        _mins: Vec3,
        _maxs: Vec3,
        _end: Vec3,
    ) -> Option<Trace> {
        None
    }
    /// `Mod_HullForStudio`: build hitbox hulls. None = fallback to bbox hull.
    #[allow(clippy::too_many_arguments)]
    fn studio_hulls(
        &mut self,
        _ent: usize,
        _frame: i32,
        _sequence: i32,
        _angles: Vec3,
        _origin: Vec3,
        _size: Vec3,
        _controller: [u8; 4],
        _blending: [u8; 2],
    ) -> Option<Vec<Hull>> {
        None
    }
    /// `Mod_HitgroupForStudioHull`; C maps hitbox index to hitgroup, 0 generic.
    fn hitgroup_for_studio_hull(&self, _i: usize) -> i32 {
        0
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct NoHooks;
impl Hooks for NoHooks {}

// ===========================================================================
// Server world state
// ===========================================================================

pub struct SvWorld {
    pub edicts: Vec<Edict>,
    pub models: Vec<Option<Model>>,
    /// Index into `models` of the world model (C `sv.worldmodel`).
    pub world_model: usize,
    /// `world.hull_sizes` (dedup).
    pub hull_sizes: [[f32; 3]; MAX_MAP_HULLS],
    /// Static box hull (C `box_hull`), re-inited by `clear_world`.
    pub box_hull: Hull,
    pub areanodes: Vec<AreaNode>,
    pub touch_link_semaphore: bool,
    // cvars / config (dedup: server.h sv.* / convars)
    pub quakehulls: i32,            // sv_quakehulls
    pub groupop: i32,               // svs.groupop
    pub groupmask: i32,             // svs.groupmask
    pub players_only: bool,         // SVF_PLAYERSONLY
    pub clienttrace: f32,           // sv_clienttrace
    pub trace_flags: u32,           // svgame.globals.trace_flags (FTRACE_*)
    pub transform_trace_aabb: bool, // ENGINE_TRANSFORM_TRACE_AABB feature
    pub lm_sample_size: f32,        // world.lm_sample_size (LM_SAMPLE_SIZE macro)
    pub game_gravity: f32,          // svgame.movevars.gravity
    pub max_velocity: f32,          // sv_maxvelocity
    pub frame_time: f32,            // host.frametime
    pub lighting_modulate: f32,     // sv_lighting_modulate
    pub world_size: Vec3,           // world.size[2] used by SV_LightForEntity
    pub player_mins: [[f32; 3]; MAX_MAP_HULLS], // svgame.pmove
    pub player_maxs: [[f32; 3]; MAX_MAP_HULLS],
    pub server_active: bool, // sv.state == ss_active
    pub point_color: Vec3,   // static sv_pointColor
    pub lightstyles: Vec<LightStyle>,
    // outputs / recorded side effects
    pub touched: Vec<(usize, usize)>, // (touch, ent) pfnTouch calls, in order
    pub reliable_lightstyles: Vec<LightStyleMsg>,
    pub errors: Vec<String>, // Host_MapDesignError / Host_Error messages
    pub last_trace: Trace,   // SV_CopyTraceToGlobal sink (dedup stub)
}

impl Default for SvWorld {
    fn default() -> Self {
        SvWorld {
            edicts: Vec::new(),
            models: Vec::new(),
            world_model: 0,
            hull_sizes: [[0.0; 3]; MAX_MAP_HULLS],
            box_hull: init_box_hull(),
            areanodes: Vec::new(),
            touch_link_semaphore: false,
            quakehulls: 0,
            groupop: 0,
            groupmask: 0,
            players_only: false,
            clienttrace: 0.0,
            trace_flags: 0,
            transform_trace_aabb: false,
            lm_sample_size: 16.0,
            game_gravity: 800.0,
            max_velocity: 2000.0,
            frame_time: 0.0,
            lighting_modulate: 1.0,
            world_size: VEC3_ORIGIN,
            player_mins: [[0.0; 3]; MAX_MAP_HULLS],
            player_maxs: [[0.0; 3]; MAX_MAP_HULLS],
            server_active: false,
            point_color: VEC3_ORIGIN,
            lightstyles: vec![LightStyle::default(); MAX_LIGHTSTYLES],
            touched: Vec::new(),
            reliable_lightstyles: Vec::new(),
            errors: Vec::new(),
            last_trace: Trace::default(),
        }
    }
}

/// `moveclip_t` (sv_world.c local struct).
#[derive(Clone, Debug)]
pub struct MoveClip {
    pub boxmins: Vec3,
    pub boxmaxs: Vec3,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub mins2: Vec3,
    pub maxs2: Vec3,
    pub start: Vec3,
    pub end: Vec3,
    pub passedict: usize,
    pub trace: Trace,
    pub move_type: i32,
    pub flags: i32,
}

impl SvWorld {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn model(&self, modelindex: i32) -> Option<&Model> {
        if modelindex < 0 {
            return None;
        }
        self.models.get(modelindex as usize).and_then(|m| m.as_ref())
    }

    pub fn model_type(&self, modelindex: i32) -> Option<ModType> {
        self.model(modelindex).map(|m| m.mod_type)
    }

    pub fn edict(&self, id: usize) -> &Edict {
        &self.edicts[id]
    }

    fn error(&mut self, msg: String) {
        self.errors.push(msg);
    }

    /// Port of `SV_HullForBox` against the stored static box hull.
    pub fn hull_for_box(&mut self, mins: Vec3, maxs: Vec3) -> Hull {
        self.box_hull.planes[0].dist = maxs[0];
        self.box_hull.planes[1].dist = mins[0];
        self.box_hull.planes[2].dist = maxs[1];
        self.box_hull.planes[3].dist = mins[1];
        self.box_hull.planes[4].dist = maxs[2];
        self.box_hull.planes[5].dist = mins[2];
        self.box_hull.clone()
    }

    /// Port of `SV_HullForBsp`. Returns (hull clone, offset incl. origin),
    /// or None after recording the design error (C returns NULL).
    pub fn hull_for_bsp(
        &mut self,
        ent_id: usize,
        mins: Vec3,
        maxs: Vec3,
    ) -> Option<(Hull, Vec3)> {
        let (modelindex, ent_solid, origin) = {
            let e = &self.edicts[ent_id];
            (e.modelindex, e.solid, e.origin)
        };
        let model = match self.model(modelindex) {
            Some(m) if m.mod_type == ModType::Brush => m.clone(),
            other => {
                let t = other.map(|m| m.mod_type as i32).unwrap_or(-1);
                self.error(format!(
                    "Entity {} SOLID_BSP with a non bsp model {}",
                    ent_id, t
                ));
                return None;
            }
        };
        let (hn, mut offset) = hull_for_bsp_select(
            &model,
            &self.hull_sizes,
            self.quakehulls,
            ent_solid,
            mins,
            maxs,
        );
        offset = vadd(offset, origin);
        Some((model.hulls[hn].clone(), offset))
    }

    /// Port of `SV_HullForEntity`. Returns (hull, offset).
    pub fn hull_for_entity(
        &mut self,
        ent_id: usize,
        mins: Vec3,
        maxs: Vec3,
    ) -> Option<(Hull, Vec3)> {
        let (solid, movetype, e_mins, e_maxs, origin) = {
            let e = &self.edicts[ent_id];
            (e.solid, e.movetype, e.mins, e.maxs, e.origin)
        };
        if solid == SOLID_BSP {
            if movetype != MOVETYPE_PUSH && movetype != MOVETYPE_PUSHSTEP {
                self.error("'ent' has SOLID_BSP without MOVETYPE_PUSH or MOVETYPE_PUSHSTEP".into());
            }
            self.hull_for_bsp(ent_id, mins, maxs)
        } else {
            let hullmins = vsub(e_mins, maxs);
            let hullmaxs = vsub(e_maxs, mins);
            let hull = self.hull_for_box(hullmins, hullmaxs);
            Some((hull, origin))
        }
    }

    /// Port of `SV_HullForStudioModel`. Returns (hulls, offset); C's
    /// `*numhitboxes` is `hulls.len()`. Studio hitbox building itself is
    /// delegated to `Hooks::studio_hulls` (dedup: Mod_HullForStudio);
    /// without it the bbox hull is used, exactly like C's fallback.
    pub fn hull_for_studio_model<H: Hooks>(
        &mut self,
        ent_id: usize,
        mins: Vec3,
        maxs: Vec3,
        hooks: &mut H,
    ) -> (Vec<Hull>, Vec3) {
        let mut scale = 0.5f32;
        if self.model(self.edicts[ent_id].modelindex).is_none() {
            let (h, off) = self
                .hull_for_entity(ent_id, mins, maxs)
                .unwrap_or_else(|| (hull_for_box(VEC3_ORIGIN, VEC3_ORIGIN), VEC3_ORIGIN));
            return (vec![h], off);
        }
        let mut size = vsub(maxs, mins);
        let mut is_point_trace = false;
        let ent_flags = self.edicts[ent_id].flags;
        if vec_is_null(size) && (self.trace_flags & FTRACE_SIMPLEBOX) == 0 {
            is_point_trace = true;
            if ent_flags & (FL_CLIENT | FL_FAKECLIENT) != 0 {
                if self.clienttrace == 0.0 {
                    is_point_trace = false;
                } else {
                    scale = self.clienttrace * 0.5;
                    size = [1.0, 1.0, 1.0];
                }
            }
        }
        let model_flags = self
            .model(self.edicts[ent_id].modelindex)
            .map(|m| m.flags)
            .unwrap_or(0);
        if model_flags & STUDIO_TRACE_HITBOX != 0 || is_point_trace {
            let scaled_size = vscale(size, scale);
            let e = &self.edicts[ent_id];
            let (frame, sequence, angles0, origin, controller0, blending0) = (
                e.frame,
                e.sequence,
                e.angles,
                e.origin,
                e.controller,
                e.blending,
            );
            let (controller, blending, angles) =
                if ent_flags & (FL_CLIENT | FL_FAKECLIENT) != 0 {
                    let mut angles = angles0;
                    let mut i_blend: i32 = 0;
                    if let Some(seq) = self
                        .model(self.edicts[ent_id].modelindex)
                        .and_then(|m| m.seqdescs.get(sequence.max(0) as usize))
                    {
                        let seq = *seq;
                        studio_player_blend(&seq, &mut i_blend, &mut angles[PITCH]);
                    }
                    (
                        [0x7F; 4],
                        [i_blend as u8, 0],
                        angles,
                    )
                } else {
                    (controller0, blending0, angles0)
                };
            if let Some(hulls) = hooks.studio_hulls(
                ent_id,
                frame,
                sequence,
                angles,
                origin,
                scaled_size,
                controller,
                blending,
            ) {
                if !hulls.is_empty() {
                    return (hulls, VEC3_ORIGIN);
                }
            }
        }
        let (h, off) = self
            .hull_for_entity(ent_id, mins, maxs)
            .unwrap_or_else(|| (hull_for_box(VEC3_ORIGIN, VEC3_ORIGIN), VEC3_ORIGIN));
        (vec![h], off)
    }

    // -----------------------------------------------------------------------
    // Area tree (SV_CreateAreaNode / SV_ClearWorld / linked lists)
    // -----------------------------------------------------------------------

    /// Port of `SV_CreateAreaNode` (recursive, arena indices).
    /// Returns the new node index (0 for the root when built from empty).
    pub fn create_area_node(&mut self, depth: i32, mins: Vec3, maxs: Vec3) -> usize {
        let idx = self.areanodes.len();
        self.areanodes.push(AreaNode::default());
        if depth == AREA_DEPTH {
            self.areanodes[idx].axis = -1;
            return idx;
        }
        let size = vsub(maxs, mins);
        let axis = if size[0] > size[1] { 0 } else { 1 };
        let dist = 0.5 * (maxs[axis] + mins[axis]);
        self.areanodes[idx].axis = axis as i32;
        self.areanodes[idx].dist = dist;
        let (mins1, mut maxs1) = (mins, maxs);
        let (mut mins2, maxs2) = (mins, maxs);
        maxs1[axis] = dist;
        mins2[axis] = dist;
        // C: children[0] = upper half (mins2,maxs2), children[1] = lower.
        let c0 = self.create_area_node(depth + 1, mins2, maxs2);
        let c1 = self.create_area_node(depth + 1, mins1, maxs1);
        self.areanodes[idx].children = [Some(c0), Some(c1)];
        idx
    }

    /// Port of `SV_ClearWorld`.
    pub fn clear_world(&mut self) {
        self.box_hull = init_box_hull();
        for ls in self.lightstyles.iter_mut() {
            ls.value = 256.0;
            ls.time = 0.0;
        }
        self.areanodes.clear();
        self.touch_link_semaphore = false;
        let (mins, maxs) = self
            .model(self.world_model as i32)
            .map(|m| (m.mins, m.maxs))
            .unwrap_or((VEC3_ORIGIN, VEC3_ORIGIN));
        self.create_area_node(0, mins, maxs);
    }

    /// Port of `SV_UnlinkEdict`.
    pub fn unlink_edict(&mut self, ent_id: usize) {
        let node_idx = match self.edicts[ent_id].area_node.take() {
            Some(n) => n,
            None => return,
        };
        let node = &mut self.areanodes[node_idx];
        node.trigger_edicts.retain(|&i| i != ent_id);
        node.solid_edicts.retain(|&i| i != ent_id);
        node.water_edicts.retain(|&i| i != ent_id);
    }

    /// `SV_FindTouchedLeafs` over `mins`/`maxs` (C uses absmin/absmax).
    /// `headnode` receives the first straddling node index (C semantics:
    /// only while still -1). Leaf numbers are 1-based-off-dummy like C.
    pub fn find_touched_leafs(
        &mut self,
        tree: &BspTree,
        child: NodeChild,
        absmin: Vec3,
        absmax: Vec3,
        ent_id: usize,
        headnode: &mut i32,
    ) {
        match child {
            NodeChild::Leaf(li) => {
                if tree.leafs.get(li).copied().unwrap_or(CONTENTS_EMPTY) == CONTENTS_SOLID {
                    return;
                }
                let num = self.edicts[ent_id].num_leafs;
                if num > (MAX_ENT_LEAFS as i32 - 1) {
                    self.edicts[ent_id].num_leafs = MAX_ENT_LEAFS as i32 + 1;
                } else {
                    let leafnum = li as i32 - 1;
                    self.edicts[ent_id].leafnums[num as usize] = leafnum as i16;
                    self.edicts[ent_id].num_leafs += 1;
                }
            }
            NodeChild::Node(ni) => {
                let node = &tree.nodes[ni];
                if node.contents == CONTENTS_SOLID {
                    return;
                }
                let plane = &tree.planes[node.plane_idx];
                let sides = box_on_plane_side_macro(absmin, absmax, plane);
                if sides == 3 && *headnode == -1 {
                    *headnode = ni as i32;
                }
                if sides & 1 != 0 {
                    // borrow split: clone child refs out of the tree borrow.
                    let c = node.children[0];
                    self.find_touched_leafs(tree, c, absmin, absmax, ent_id, headnode);
                }
                if sides & 2 != 0 {
                    let c = node.children[1];
                    self.find_touched_leafs(tree, c, absmin, absmax, ent_id, headnode);
                }
            }
        }
    }

    /// Port of `SV_HeadnodeVisible`.
    pub fn headnode_visible(
        &self,
        tree: &BspTree,
        child: NodeChild,
        visbits: &[u8],
        lastleaf: &mut Option<i32>,
    ) -> bool {
        match child {
            NodeChild::Leaf(li) => {
                let leafnum = li as i32 - 1;
                if leafnum < 0 {
                    return false;
                }
                let byte = visbits.get((leafnum >> 3) as usize).copied().unwrap_or(0);
                if byte & (1u8 << (leafnum & 7)) == 0 {
                    return false;
                }
                *lastleaf = Some(leafnum);
                true
            }
            NodeChild::Node(ni) => {
                let node = &tree.nodes[ni];
                if node.contents == CONTENTS_SOLID {
                    return false;
                }
                let c0 = node.children[0];
                if self.headnode_visible(tree, c0, visbits, lastleaf) {
                    return true;
                }
                let c1 = node.children[1];
                self.headnode_visible(tree, c1, visbits, lastleaf)
            }
        }
    }

    /// Default `pfnSetAbsBox` equivalent (game DLL hook in C): abs box =
    /// origin + mins/maxs (dedup: HL SetAbsBox).
    fn set_abs_box(&mut self, ent_id: usize) {
        let e = &mut self.edicts[ent_id];
        e.absmin = vadd(e.origin, e.mins);
        e.absmax = vadd(e.origin, e.maxs);
    }

    /// Port of `SV_LinkEdict`.
    pub fn link_edict<H: Hooks>(&mut self, ent_id: usize, touch_triggers: bool, hooks: &mut H) {
        if self.edicts[ent_id].area_node.is_some() {
            self.unlink_edict(ent_id);
        }
        if ent_id == 0 {
            return; // don't add the world
        }
        if !self.edicts[ent_id].is_valid() {
            return; // never add freed ents
        }
        self.set_abs_box(ent_id);

        let (movetype, aiment) = {
            let e = &self.edicts[ent_id];
            (e.movetype, e.aiment)
        };
        if movetype == MOVETYPE_FOLLOW {
            if let Some(ai) = aiment {
                if self.edicts.get(ai).map(|e| e.is_valid()).unwrap_or(false) {
                    let (hn, nl, ln) = {
                        let a = &self.edicts[ai];
                        (a.headnode, a.num_leafs, a.leafnums)
                    };
                    let e = &mut self.edicts[ent_id];
                    e.headnode = hn;
                    e.num_leafs = nl;
                    e.leafnums = ln;
                }
            }
        } else {
            self.edicts[ent_id].num_leafs = 0;
            self.edicts[ent_id].headnode = -1;
            let mut headnode = -1i32;
            let modelindex = self.edicts[ent_id].modelindex;
            let (absmin, absmax) = {
                let e = &self.edicts[ent_id];
                (e.absmin, e.absmax)
            };
            if modelindex != 0 {
                if let Some(model) = self.model(self.world_model as i32).cloned() {
                    if !model.tree.nodes.is_empty() {
                        self.find_touched_leafs(
                            &model.tree,
                            NodeChild::Node(0),
                            absmin,
                            absmax,
                            ent_id,
                            &mut headnode,
                        );
                    }
                }
            }
            if self.edicts[ent_id].num_leafs > MAX_ENT_LEAFS as i32 {
                let e = &mut self.edicts[ent_id];
                e.leafnums = [-1; MAX_ENT_LEAFS];
                e.num_leafs = 0;
                e.headnode = headnode;
            }
        }

        let (solid, skin) = {
            let e = &self.edicts[ent_id];
            (e.solid, e.skin)
        };
        if solid == SOLID_NOT && skin >= CONTENTS_EMPTY {
            return;
        }

        // find the first area node the ent's box crosses
        let (absmin, absmax) = {
            let e = &self.edicts[ent_id];
            (e.absmin, e.absmax)
        };
        let mut node_idx = 0usize;
        loop {
            let node = &self.areanodes[node_idx];
            if node.axis == -1 {
                break;
            }
            let axis = node.axis as usize;
            if absmin[axis] > node.dist {
                node_idx = node.children[0].expect("area tree child");
            } else if absmax[axis] < node.dist {
                node_idx = node.children[1].expect("area tree child");
            } else {
                break;
            }
        }
        self.edicts[ent_id].area_node = Some(node_idx);
        if solid == SOLID_TRIGGER {
            self.areanodes[node_idx].trigger_edicts.push(ent_id);
        } else if solid == SOLID_NOT && skin < CONTENTS_EMPTY {
            self.areanodes[node_idx].water_edicts.push(ent_id);
        } else {
            self.areanodes[node_idx].solid_edicts.push(ent_id);
        }

        if touch_triggers && !self.touch_link_semaphore {
            self.touch_link_semaphore = true;
            self.touch_links(ent_id, 0, hooks);
            self.touch_link_semaphore = false;
        }
    }

    /// Port of `SV_TouchLinks`. Touch callbacks are recorded
    /// (`touched`) and forwarded to `hooks.on_touch`.
    pub fn touch_links<H: Hooks>(&mut self, ent_id: usize, node_idx: usize, hooks: &mut H) {
        let trigger_ids: Vec<usize> = self.areanodes[node_idx].trigger_edicts.clone();
        for touch_id in trigger_ids {
            if let Some(allow) = hooks.trigger_touch(ent_id, touch_id) {
                if !allow {
                    continue;
                }
            } else {
                let (t_solid, t_group, e_group, t_absmin, t_absmax, t_modelindex, t_angles, t_flags) = {
                    let t = &self.edicts[touch_id];
                    (
                        t.solid,
                        t.groupinfo,
                        self.edicts[ent_id].groupinfo,
                        t.absmin,
                        t.absmax,
                        t.modelindex,
                        t.angles,
                        t.flags,
                    )
                };
                let _ = t_flags;
                if touch_id == ent_id || t_solid != SOLID_TRIGGER {
                    continue;
                }
                if t_group != 0 && e_group != 0 {
                    let both = t_group & e_group;
                    if (self.groupop == 0 && both == 0) || (self.groupop == 1 && both != 0) {
                        continue;
                    }
                }
                let (e_absmin, e_absmax, e_mins, e_maxs, e_origin) = {
                    let e = &self.edicts[ent_id];
                    (e.absmin, e.absmax, e.mins, e.maxs, e.origin)
                };
                if !bounds_intersect(e_absmin, e_absmax, t_absmin, t_absmax) {
                    continue;
                }
                if self.model_type(t_modelindex) == Some(ModType::Brush) {
                    let model_flags = self.model(t_modelindex).map(|m| m.flags).unwrap_or(0);
                    match self.hull_for_bsp(touch_id, e_mins, e_maxs) {
                        Some((hull, offset)) => {
                            let test = if model_flags & MODEL_HAS_ORIGIN != 0
                                && !vec_is_null(t_angles)
                            {
                                let m = matrix_create_from_entity(t_angles, offset, 1.0);
                                matrix_vector_itransform(&m, e_origin)
                            } else {
                                vsub(e_origin, offset)
                            };
                            if pm_hull_point_contents(Some(&hull), hull.firstclipnode, test)
                                != CONTENTS_SOLID
                            {
                                continue;
                            }
                        }
                        None => continue,
                    }
                }
            }
            if !self.players_only {
                self.touched.push((touch_id, ent_id));
                hooks.on_touch(touch_id, ent_id);
            }
        }
        let node = &self.areanodes[node_idx];
        if node.axis == -1 {
            return;
        }
        let axis = node.axis as usize;
        let dist = node.dist;
        let (e_absmin, e_absmax) = {
            let e = &self.edicts[ent_id];
            (e.absmin, e.absmax)
        };
        if e_absmax[axis] > dist {
            match node.children[0] {
                Some(c) => self.touch_links(ent_id, c, hooks),
                None => {}
            }
        }
        if e_absmin[axis] < dist {
            match self.areanodes[node_idx].children[1] {
                Some(c) => self.touch_links(ent_id, c, hooks),
                None => {}
            }
        }
    }

    // -----------------------------------------------------------------------
    // Point contents (SV_WaterLinks / SV_TruePointContents / SV_PointContents)
    // -----------------------------------------------------------------------

    /// Port of `SV_WaterLinks`.
    pub fn water_links(&mut self, origin: Vec3, pcont: &mut i32, node_idx: usize) {
        let water_ids: Vec<usize> = self.areanodes[node_idx].water_edicts.clone();
        for touch_id in water_ids {
            let (t_solid, t_group, t_modelindex, t_absmin, t_absmax, t_angles, t_skin, t_mins, t_maxs) = {
                let t = &self.edicts[touch_id];
                (
                    t.solid,
                    t.groupinfo,
                    t.modelindex,
                    t.absmin,
                    t.absmax,
                    t.angles,
                    t.skin,
                    t.mins,
                    t.maxs,
                )
            };
            if t_solid != SOLID_NOT {
                continue;
            }
            if t_group != 0 {
                if (self.groupop == 0 && (t_group & self.groupmask) == 0)
                    || (self.groupop == 1 && (t_group & self.groupmask) != 0)
                {
                    continue;
                }
            }
            if self.model_type(t_modelindex) != Some(ModType::Brush) {
                continue;
            }
            if !bounds_intersect(origin, origin, t_absmin, t_absmax) {
                continue;
            }
            let model_flags = self.model(t_modelindex).map(|m| m.flags).unwrap_or(0);
            let (hull, offset) = match self.hull_for_bsp(touch_id, VEC3_ORIGIN, VEC3_ORIGIN) {
                Some(v) => v,
                None => (self.hull_for_box(t_mins, t_maxs), VEC3_ORIGIN),
            };
            let test = if model_flags & MODEL_HAS_ORIGIN != 0 && !vec_is_null(t_angles) {
                let m = matrix_create_from_entity(t_angles, offset, 1.0);
                matrix_vector_itransform(&m, origin)
            } else {
                vsub(origin, offset)
            };
            if pm_hull_point_contents(Some(&hull), hull.firstclipnode, test) == CONTENTS_EMPTY {
                continue;
            }
            if rank_for_contents(t_skin) > rank_for_contents(*pcont) {
                *pcont = t_skin;
            }
        }
        let node = &self.areanodes[node_idx];
        if node.axis == -1 {
            return;
        }
        let axis = node.axis as usize;
        let dist = node.dist;
        if origin[axis] > dist {
            if let Some(c) = node.children[0] {
                self.water_links(origin, pcont, c);
            }
        }
        if origin[axis] < dist {
            if let Some(c) = self.areanodes[node_idx].children[1] {
                self.water_links(origin, pcont, c);
            }
        }
    }

    /// Port of `SV_TruePointContents` (null point in C = None here).
    pub fn true_point_contents(&mut self, p: Vec3) -> i32 {
        let world_hull0 = self
            .model(self.world_model as i32)
            .and_then(|m| m.hulls.first().cloned());
        let mut cont = pm_hull_point_contents(world_hull0.as_ref(), 0, p);
        if !self.areanodes.is_empty() {
            self.water_links(p, &mut cont, 0);
        }
        cont
    }

    /// Port of `SV_PointContents`.
    pub fn point_contents(&mut self, p: Vec3) -> i32 {
        let mut cont = self.true_point_contents(p);
        if cont <= CONTENTS_CURRENT_0 && cont >= CONTENTS_CURRENT_DOWN {
            cont = CONTENTS_WATER;
        }
        cont
    }

    // -----------------------------------------------------------------------
    // Hull tracing (SV_RecursiveHullCheck / SV_ClipMoveToEntity)
    // -----------------------------------------------------------------------

    /// Port of `SV_RecursiveHullCheck`. C calls `Host_Error` on a bad node
    /// number; here that returns false (see module docs).
    pub fn recursive_hull_check(
        &self,
        hull: &Hull,
        num: i32,
        p1f: f32,
        p2f: f32,
        p1: Vec3,
        p2: Vec3,
        trace: &mut Trace,
    ) -> bool {
        if num < 0 {
            if num != CONTENTS_SOLID {
                trace.allsolid = false;
                if num == CONTENTS_EMPTY {
                    trace.inopen = true;
                } else {
                    trace.inwater = true;
                }
            } else {
                trace.startsolid = true;
            }
            return true;
        }
        if num < hull.firstclipnode || num > hull.lastclipnode {
            return false; // C: Host_Error("bad node number")
        }
        if hull.clipnodes.is_empty() {
            return false;
        }
        let node = hull.clipnodes[num as usize];
        let plane = hull.planes[node.planenum as usize];
        let (t1, t2) = if plane.r#type < 3 {
            let t = plane.r#type as usize;
            (p1[t] - plane.dist, p2[t] - plane.dist)
        } else {
            (plane.diff(p1), plane.diff(p2))
        };
        if t1 >= 0.0 && t2 >= 0.0 {
            return self.recursive_hull_check(hull, node.children[0], p1f, p2f, p1, p2, trace);
        }
        if t1 < 0.0 && t2 < 0.0 {
            return self.recursive_hull_check(hull, node.children[1], p1f, p2f, p1, p2, trace);
        }
        // put crosspoint DIST_EPSILON pixels on the near side
        let mut frac = if t1 < 0.0 {
            (t1 + DIST_EPSILON) / (t1 - t2)
        } else {
            (t1 - DIST_EPSILON) / (t1 - t2)
        };
        if frac < 0.0 {
            frac = 0.0;
        }
        if frac > 1.0 {
            frac = 1.0;
        }
        let mut midf = p1f + (p2f - p1f) * frac;
        let mut mid = vector_lerp(p1, frac, p2);
        let side = (t1 < 0.0) as usize;
        if !self.recursive_hull_check(hull, node.children[side], p1f, midf, p1, mid, trace) {
            return false;
        }
        if pm_hull_point_contents(Some(hull), node.children[side ^ 1], mid) != CONTENTS_SOLID {
            return self.recursive_hull_check(
                hull,
                node.children[side ^ 1],
                midf,
                p2f,
                mid,
                p2,
                trace,
            );
        }
        if trace.allsolid {
            return false; // never got out of the solid area
        }
        // other side of the node is solid: impact point
        if side == 0 {
            trace.plane_normal = plane.normal;
            trace.plane_dist = plane.dist;
        } else {
            trace.plane_normal = vscale(plane.normal, -1.0);
            trace.plane_dist = -plane.dist;
        }
        while pm_hull_point_contents(Some(hull), hull.firstclipnode, mid) == CONTENTS_SOLID {
            frac -= 0.1;
            if frac < 0.0 || !frac.is_finite() {
                trace.fraction = midf;
                trace.endpos = mid;
                return false;
            }
            midf = p1f + (p2f - p1f) * frac;
            mid = vector_lerp(p1, frac, p2);
        }
        trace.fraction = midf;
        trace.endpos = mid;
        false
    }

    /// Port of `SV_ClipMoveToEntity`.
    pub fn clip_move_to_entity<H: Hooks>(
        &mut self,
        ent_id: usize,
        start: Vec3,
        mins: Vec3,
        maxs: Vec3,
        end: Vec3,
        hooks: &mut H,
    ) -> Trace {
        let mut trace = Trace::default();
        trace.endpos = end;
        trace.fraction = 1.0;
        trace.allsolid = true;

        let (ent_solid, ent_angles, ent_origin, modelindex) = {
            let e = &self.edicts[ent_id];
            (e.solid, e.angles, e.origin, e.modelindex)
        };
        let is_studio = self.model_type(modelindex) == Some(ModType::Studio);
        let (hulls, mut offset): (Vec<Hull>, Vec3) = if is_studio {
            self.hull_for_studio_model(ent_id, mins, maxs, hooks)
        } else {
            match self.hull_for_entity(ent_id, mins, maxs) {
                Some((h, o)) => (vec![h], o),
                None => return trace, // prevent crash on incorrect hull
            }
        };
        let hullcount = hulls.len();

        let rotated = ent_solid == SOLID_BSP && !vec_is_null(ent_angles);
        let transform_bbox = self.transform_trace_aabb
            && (check_angles(ent_angles[0]) || check_angles(ent_angles[2]))
            && !vec_is_null(mins);

        let mut matrix: Mat4 = [[0.0; 4]; 4];
        let (mut start_l, mut end_l) = if rotated {
            let m_origin = if transform_bbox { ent_origin } else { offset };
            matrix = matrix_create_from_entity(ent_angles, m_origin, 1.0);
            let mut sl = matrix_vector_itransform(&matrix, start);
            let mut el = matrix_vector_itransform(&matrix, end);
            if transform_bbox {
                let (out_mins, _out_maxs) = world_transform_aabb(&matrix, mins, maxs);
                offset = vsub(hulls[0].clip_mins, out_mins);
                for j in 0..3 {
                    if sl[j] >= 0.0 {
                        sl[j] -= offset[j];
                    } else {
                        sl[j] += offset[j];
                    }
                    if el[j] >= 0.0 {
                        el[j] -= offset[j];
                    } else {
                        el[j] += offset[j];
                    }
                }
            }
            (sl, el)
        } else {
            (vsub(start, offset), vsub(end, offset))
        };

        if hullcount == 1 {
            self.recursive_hull_check(
                &hulls[0],
                hulls[0].firstclipnode,
                0.0,
                1.0,
                start_l,
                end_l,
                &mut trace,
            );
        } else {
            let mut last_hitgroup = 0usize;
            for (i, hull) in hulls.iter().enumerate() {
                let mut th = Trace::default();
                th.endpos = end;
                th.fraction = 1.0;
                th.allsolid = true;
                self.recursive_hull_check(
                    hull,
                    hull.firstclipnode,
                    0.0,
                    1.0,
                    start_l,
                    end_l,
                    &mut th,
                );
                if i == 0 || th.allsolid || th.startsolid || th.fraction < trace.fraction {
                    if trace.startsolid {
                        trace = th;
                        trace.startsolid = true;
                    } else {
                        trace = th;
                    }
                    last_hitgroup = i;
                }
            }
            trace.hitgroup = hooks.hitgroup_for_studio_hull(last_hitgroup);
        }
        let _ = (&mut start_l, &mut end_l);

        if trace.fraction != 1.0 {
            trace.endpos = vector_lerp(start, trace.fraction, end);
            if rotated {
                let (n, d) =
                    matrix_transform_positive_plane(&matrix, trace.plane_normal, trace.plane_dist);
                trace.plane_normal = n;
                trace.plane_dist = d;
            } else {
                trace.plane_dist = dot(trace.endpos, trace.plane_normal);
            }
        }
        if trace.fraction < 1.0 || trace.startsolid {
            trace.ent = Some(ent_id);
        }
        trace
    }

    /// Port of `SV_CustomClipMoveToEntity`.
    pub fn custom_clip_move_to_entity<H: Hooks>(
        &self,
        ent_id: usize,
        start: Vec3,
        mins: Vec3,
        maxs: Vec3,
        end: Vec3,
        hooks: &mut H,
    ) -> Trace {
        let mut trace = Trace::default();
        trace.endpos = end;
        trace.allsolid = true;
        trace.fraction = 1.0;
        match hooks.custom_clip(ent_id, start, mins, maxs, end) {
            Some(t) => t,
            None => {
                trace.allsolid = false;
                trace
            }
        }
    }

    /// Port of `SV_ClipToLinks` (static in C).
    pub fn clip_to_links<H: Hooks>(&mut self, node_idx: usize, clip: &mut MoveClip, hooks: &mut H) {
        let solid_ids: Vec<usize> = self.areanodes[node_idx].solid_edicts.clone();
        for touch_id in solid_ids {
            let (t_group, t_solid, t_movetype, t_flags, t_modelindex, t_absmin, t_absmax, t_owner, t_rendermode, t_size_null) = {
                let t = &self.edicts[touch_id];
                (
                    t.groupinfo,
                    t.solid,
                    t.movetype,
                    t.flags,
                    t.modelindex,
                    t.absmin,
                    t.absmax,
                    t.owner,
                    t.rendermode,
                    vec_is_null(t.size()),
                )
            };
            let pass_valid = self.edicts.get(clip.passedict).map(|e| e.is_valid()).unwrap_or(false);
            let p_group = self.edicts[clip.passedict].groupinfo;
            let p_flags = self.edicts[clip.passedict].flags;
            let p_solid = self.edicts[clip.passedict].solid;
            let p_owner = self.edicts[clip.passedict].owner;
            let p_size_null = vec_is_null(self.edicts[clip.passedict].size());

            if t_group != 0 && pass_valid && p_group != 0 {
                let both = t_group & p_group;
                if (self.groupop == 0 && both == 0) || (self.groupop == 1 && both != 0) {
                    continue;
                }
            }
            if touch_id == clip.passedict || t_solid == SOLID_NOT {
                continue;
            }
            if t_solid == SOLID_TRIGGER {
                self.error("trigger in clipping list".into());
                self.edicts[touch_id].solid = SOLID_NOT;
            }
            if !hooks.should_collide(touch_id, clip.passedict) {
                continue;
            }
            if t_solid == SOLID_BSP || t_solid == SOLID_CUSTOM {
                if t_flags & FL_MONSTERCLIP != 0 {
                    if !pass_valid || (p_flags & FL_MONSTERCLIP) == 0 {
                        continue;
                    }
                }
            } else if clip.move_type == MOVE_NOMONSTERS && t_movetype != MOVETYPE_PUSHSTEP {
                continue;
            }
            if self.model_type(t_modelindex) == Some(ModType::Brush)
                && (clip.flags & FMOVE_IGNORE_GLASS) != 0
            {
                if t_rendermode != K_RENDER_NORMAL && (t_flags & FL_WORLDBRUSH) == 0 {
                    continue;
                }
            }
            if !bounds_intersect(clip.boxmins, clip.boxmaxs, t_absmin, t_absmax) {
                continue;
            }
            if pass_valid && p_solid == SOLID_TRIGGER && (t_flags & (FL_CLIENT | FL_FAKECLIENT)) != 0 {
                continue;
            }
            // points never interact
            if pass_valid && !p_size_null && t_size_null {
                continue;
            }
            if clip.trace.allsolid {
                return;
            }
            if pass_valid {
                if t_owner == Some(clip.passedict) {
                    continue; // don't clip against own missiles
                }
                if p_owner == Some(touch_id) {
                    continue; // don't clip against owner
                }
            }
            let trace = if t_solid == SOLID_CUSTOM {
                self.custom_clip_move_to_entity(
                    touch_id,
                    clip.start,
                    clip.mins,
                    clip.maxs,
                    clip.end,
                    hooks,
                )
            } else if t_flags & FL_MONSTER != 0 {
                self.clip_move_to_entity(touch_id, clip.start, clip.mins2, clip.maxs2, clip.end, hooks)
            } else {
                self.clip_move_to_entity(touch_id, clip.start, clip.mins, clip.maxs, clip.end, hooks)
            };
            clip.trace = world_combine_traces(&mut clip.trace, &trace, touch_id);
        }
        let node = &self.areanodes[node_idx];
        if node.axis == -1 {
            return;
        }
        let axis = node.axis as usize;
        let dist = node.dist;
        if clip.boxmaxs[axis] > dist {
            if let Some(c) = node.children[0] {
                self.clip_to_links(c, clip, hooks);
            }
        }
        if clip.boxmins[axis] < dist {
            if let Some(c) = self.areanodes[node_idx].children[1] {
                self.clip_to_links(c, clip, hooks);
            }
        }
    }

    /// Port of `SV_ClipToWorldBrush`.
    pub fn clip_to_world_brush(&mut self, node_idx: usize, clip: &mut MoveClip, hooks: &mut NoHooks) {
        let solid_ids: Vec<usize> = self.areanodes[node_idx].solid_edicts.clone();
        for touch_id in solid_ids {
            let (t_solid, t_flags, t_absmin, t_absmax) = {
                let t = &self.edicts[touch_id];
                (t.solid, t.flags, t.absmin, t.absmax)
            };
            if t_solid != SOLID_BSP || touch_id == clip.passedict || (t_flags & FL_WORLDBRUSH) == 0 {
                continue;
            }
            if !bounds_intersect(clip.boxmins, clip.boxmaxs, t_absmin, t_absmax) {
                continue;
            }
            if clip.trace.allsolid {
                return;
            }
            let trace = self.clip_move_to_entity(touch_id, clip.start, clip.mins, clip.maxs, clip.end, hooks);
            clip.trace = world_combine_traces(&mut clip.trace, &trace, touch_id);
        }
        let node = &self.areanodes[node_idx];
        if node.axis == -1 {
            return;
        }
        let axis = node.axis as usize;
        let dist = node.dist;
        if clip.boxmaxs[axis] > dist {
            if let Some(c) = node.children[0] {
                self.clip_to_world_brush(c, clip, hooks);
            }
        }
        if clip.boxmins[axis] < dist {
            if let Some(c) = self.areanodes[node_idx].children[1] {
                self.clip_to_world_brush(c, clip, hooks);
            }
        }
    }

    /// Clip against the world model (C: `SV_ClipMoveToEntity(EDICT_NUM(0), ...)`).
    /// Needs edict 0 present with the world modelindex; otherwise traces
    /// hull 0 directly with zero offset.
    fn clip_to_world<H: Hooks>(
        &mut self,
        start: Vec3,
        mins: Vec3,
        maxs: Vec3,
        end: Vec3,
        hooks: &mut H,
    ) -> Trace {
        if !self.edicts.is_empty() {
            self.clip_move_to_entity(0, start, mins, maxs, end, hooks)
        } else {
            let mut trace = Trace::default();
            trace.endpos = end;
            trace.fraction = 1.0;
            trace.allsolid = true;
            if let Some(hull) = self.model(self.world_model as i32).and_then(|m| m.hulls.first().cloned()) {
                self.recursive_hull_check(&hull, hull.firstclipnode, 0.0, 1.0, start, end, &mut trace);
                if trace.fraction != 1.0 {
                    trace.endpos = vector_lerp(start, trace.fraction, end);
                    trace.plane_dist = dot(trace.endpos, trace.plane_normal);
                }
            }
            trace
        }
    }

    /// Port of `SV_Move`. `e` = passee edict id (C defaults to world ent 0).
    pub fn sv_move<H: Hooks>(
        &mut self,
        start: Vec3,
        mins: Vec3,
        maxs: Vec3,
        end: Vec3,
        move_type_flags: i32,
        e: Option<usize>,
        hooks: &mut H,
    ) -> Trace {
        let mut clip = MoveClip {
            boxmins: VEC3_ORIGIN,
            boxmaxs: VEC3_ORIGIN,
            mins,
            maxs,
            mins2: mins,
            maxs2: maxs,
            start,
            end,
            passedict: e.unwrap_or(0),
            trace: Trace::default(),
            move_type: 0,
            flags: 0,
        };
        clip.trace = self.clip_to_world(start, mins, maxs, end, hooks);
        if clip.trace.fraction != 0.0 {
            let trace_endpos = clip.trace.endpos;
            let trace_fraction = clip.trace.fraction;
            clip.trace.fraction = 1.0;
            clip.start = start;
            clip.end = trace_endpos;
            clip.move_type = move_type_flags & 0xFF;
            clip.flags = move_type_flags & 0xFF00;
            clip.passedict = e.unwrap_or(0);
            clip.mins = mins;
            clip.maxs = maxs;
            if clip.move_type == MOVE_MISSILE {
                clip.mins2 = [-15.0, -15.0, -15.0];
                clip.maxs2 = [15.0, 15.0, 15.0];
            } else {
                clip.mins2 = mins;
                clip.maxs2 = maxs;
            }
            let (bmin, bmax) =
                world_move_bounds(start, clip.mins2, clip.maxs2, trace_endpos);
            clip.boxmins = bmin;
            clip.boxmaxs = bmax;
            if !self.areanodes.is_empty() {
                self.clip_to_links(0, &mut clip, hooks);
            }
            clip.trace.fraction *= trace_fraction;
        }
        self.last_trace = clip.trace; // SV_CopyTraceToGlobal sink
        clip.trace
    }

    /// Port of `SV_MoveNoEnts`.
    pub fn sv_move_no_ents<H: Hooks>(
        &mut self,
        start: Vec3,
        mins: Vec3,
        maxs: Vec3,
        end: Vec3,
        move_type_flags: i32,
        e: Option<usize>,
        hooks: &mut H,
    ) -> Trace {
        let mut clip = MoveClip {
            boxmins: VEC3_ORIGIN,
            boxmaxs: VEC3_ORIGIN,
            mins,
            maxs,
            mins2: mins,
            maxs2: maxs,
            start,
            end,
            passedict: e.unwrap_or(0),
            trace: Trace::default(),
            move_type: 0,
            flags: 0,
        };
        clip.trace = self.clip_to_world(start, mins, maxs, end, hooks);
        if clip.trace.fraction != 0.0 {
            let trace_endpos = clip.trace.endpos;
            let trace_fraction = clip.trace.fraction;
            clip.trace.fraction = 1.0;
            clip.start = start;
            clip.end = trace_endpos;
            clip.move_type = move_type_flags & 0xFF;
            clip.flags = move_type_flags & 0xFF00;
            clip.passedict = e.unwrap_or(0);
            clip.mins = mins;
            clip.maxs = maxs;
            clip.mins2 = mins;
            clip.maxs2 = maxs;
            let (bmin, bmax) =
                world_move_bounds(start, clip.mins2, clip.maxs2, trace_endpos);
            clip.boxmins = bmin;
            clip.boxmaxs = bmax;
            if !self.areanodes.is_empty() {
                let mut nh = NoHooks;
                // C calls the static SV_ClipToWorldBrush which only ever
                // calls SV_ClipMoveToEntity (no custom hooks needed).
                self.clip_to_world_brush_h(0, &mut clip, hooks, &mut nh);
            }
            clip.trace.fraction *= trace_fraction;
        }
        self.last_trace = clip.trace;
        clip.trace
    }

    fn clip_to_world_brush_h<H: Hooks>(
        &mut self,
        node_idx: usize,
        clip: &mut MoveClip,
        hooks: &mut H,
        _nh: &mut NoHooks,
    ) {
        let solid_ids: Vec<usize> = self.areanodes[node_idx].solid_edicts.clone();
        for touch_id in solid_ids {
            let (t_solid, t_flags, t_absmin, t_absmax) = {
                let t = &self.edicts[touch_id];
                (t.solid, t.flags, t.absmin, t.absmax)
            };
            if t_solid != SOLID_BSP || touch_id == clip.passedict || (t_flags & FL_WORLDBRUSH) == 0 {
                continue;
            }
            if !bounds_intersect(clip.boxmins, clip.boxmaxs, t_absmin, t_absmax) {
                continue;
            }
            if clip.trace.allsolid {
                return;
            }
            let trace = self.clip_move_to_entity(touch_id, clip.start, clip.mins, clip.maxs, clip.end, hooks);
            clip.trace = world_combine_traces(&mut clip.trace, &trace, touch_id);
        }
        let node = &self.areanodes[node_idx];
        if node.axis == -1 {
            return;
        }
        let axis = node.axis as usize;
        let dist = node.dist;
        if clip.boxmaxs[axis] > dist {
            if let Some(c) = node.children[0] {
                self.clip_to_world_brush_h(c, clip, hooks, _nh);
            }
        }
        if clip.boxmins[axis] < dist {
            if let Some(c) = self.areanodes[node_idx].children[1] {
                self.clip_to_world_brush_h(c, clip, hooks, _nh);
            }
        }
    }

    /// Port of `SV_TestEntityPosition`. `blocker` = C's blocker ent.
    pub fn test_entity_position<H: Hooks>(
        &mut self,
        ent_id: usize,
        blocker: Option<usize>,
        hooks: &mut H,
    ) -> bool {
        let is_client = self.edicts[ent_id].flags & (FL_CLIENT | FL_FAKECLIENT) != 0;
        if is_client {
            let ducking = self.edicts[ent_id].flags & FL_DUCKING != 0;
            let idx = if ducking { 1 } else { 0 };
            let (mn, mx) = (self.player_mins[idx], self.player_maxs[idx]);
            let e = &mut self.edicts[ent_id];
            e.mins = mn;
            e.maxs = mx;
        }
        let (origin, mins, maxs) = {
            let e = &self.edicts[ent_id];
            (e.origin, e.mins, e.maxs)
        };
        let trace = self.sv_move(
            origin,
            mins,
            maxs,
            origin,
            MOVE_NORMAL | FMOVE_SIMPLEBOX,
            Some(ent_id),
            hooks,
        );
        let blocker_valid = blocker
            .map(|b| self.edicts.get(b).map(|e| e.is_valid()).unwrap_or(false))
            .unwrap_or(false);
        let trace_ent = trace.ent;
        let trace_ent_valid = trace_ent
            .map(|t| self.edicts.get(t).map(|e| e.is_valid()).unwrap_or(false))
            .unwrap_or(false);
        if blocker_valid && trace_ent_valid {
            let t = trace_ent.unwrap();
            if self.edicts[t].movetype == MOVETYPE_PUSH || Some(t) == blocker {
                return trace.startsolid;
            }
            return false;
        }
        trace.startsolid
    }

    // -----------------------------------------------------------------------
    // Trace surface / texture (SV_TraceSurface / SV_TraceTexture)
    // -----------------------------------------------------------------------

    /// Local copy of `PM_RecursiveSurfCheck` (pm_surface.c, dedup):
    /// walk the visual BSP tree to the segment/plane crossing and test
    /// the node's surfaces by texture coordinates.
    pub fn recursive_surf_check(
        &self,
        model: &Model,
        child: NodeChild,
        p1: Vec3,
        p2: Vec3,
    ) -> Option<usize> {
        let ni = match child {
            NodeChild::Node(n) => n,
            NodeChild::Leaf(_) => return None,
        };
        let node = &model.tree.nodes[ni];
        if node.contents < 0 {
            return None;
        }
        let plane = &model.tree.planes[node.plane_idx];
        let (t1, t2) = if plane.r#type < 3 {
            let t = plane.r#type as usize;
            (p1[t] - plane.dist, p2[t] - plane.dist)
        } else {
            (plane.diff(p1), plane.diff(p2))
        };
        if t1 >= 0.0 && t2 >= 0.0 {
            return self.recursive_surf_check(model, node.children[0], p1, p2);
        }
        if t1 < 0.0 && t2 < 0.0 {
            return self.recursive_surf_check(model, node.children[1], p1, p2);
        }
        let mut frac = t1 / (t1 - t2);
        if frac < 0.0 {
            frac = 0.0;
        }
        if frac > 1.0 {
            frac = 1.0;
        }
        let mid = vector_lerp(p1, frac, p2);
        let side = (t1 < 0.0) as usize;
        if let Some(s) = self.recursive_surf_check(model, node.children[side], p1, mid) {
            return Some(s);
        }
        for i in 0..node.numsurfaces as usize {
            let si = node.firstsurface as usize + i;
            let surf = &model.surfaces[si];
            if let Some(tex) = &surf.texinfo {
                let ds = (dot(mid, [tex.vecs[0][0], tex.vecs[0][1], tex.vecs[0][2]])
                    + tex.vecs[0][3]) as i32;
                let dt = (dot(mid, [tex.vecs[1][0], tex.vecs[1][1], tex.vecs[1][2]])
                    + tex.vecs[1][3]) as i32;
                if ds >= surf.texturemins[0] as i32 && dt >= surf.texturemins[1] as i32 {
                    let s = ds - surf.texturemins[0] as i32;
                    let t = dt - surf.texturemins[1] as i32;
                    if s <= surf.extents[0] as i32 && t <= surf.extents[1] as i32 {
                        return Some(si);
                    }
                }
            }
        }
        self.recursive_surf_check(model, node.children[side ^ 1], mid, p2)
    }

    fn trace_surface_local(
        &mut self,
        ent_id: usize,
        start: Vec3,
        end: Vec3,
    ) -> Option<(Model, usize)> {
        let modelindex = self.edicts[ent_id].modelindex;
        let model = self.model(modelindex)?.clone();
        if model.mod_type != ModType::Brush {
            return None;
        }
        let angles = self.edicts[ent_id].angles;
        let (_hull, offset) = self.hull_for_bsp(ent_id, VEC3_ORIGIN, VEC3_ORIGIN)?;
        let (mut start_l, mut end_l) = (vsub(start, offset), vsub(end, offset));
        if !vec_is_null(angles) {
            let m = matrix_create_from_entity(angles, offset, 1.0);
            start_l = matrix_vector_itransform(&m, start);
            end_l = matrix_vector_itransform(&m, end);
        }
        let first = {
            let h = self.hull_for_bsp(ent_id, VEC3_ORIGIN, VEC3_ORIGIN)?.0;
            h.firstclipnode.max(0) as usize
        };
        if first >= model.tree.nodes.len() {
            return None;
        }
        let surf = self.recursive_surf_check(&model, NodeChild::Node(first), start_l, end_l)?;
        Some((model, surf))
    }

    /// Port of `SV_TraceSurface` (returns surface index into the model).
    pub fn trace_surface(&mut self, ent_id: usize, start: Vec3, end: Vec3) -> Option<usize> {
        self.trace_surface_local(ent_id, start, end).map(|(_, s)| s)
    }

    /// Port of `SV_TraceTexture` (returns texture name).
    pub fn trace_texture(&mut self, ent_id: usize, start: Vec3, end: Vec3) -> Option<String> {
        let (model, si) = self.trace_surface_local(ent_id, start, end)?;
        let surf = model.surfaces.get(si)?;
        let tex = surf.texinfo.as_ref()?;
        tex.texture_name.clone()
    }

    // -----------------------------------------------------------------------
    // Move toss (SV_MoveToss)
    // -----------------------------------------------------------------------

    /// `SV_CheckVelocity` (sv_phys.c, dedup): NaN -> 0, clamp to maxvelocity.
    pub fn check_velocity(&mut self, ent_id: usize) {
        let mv = self.max_velocity;
        let e = &mut self.edicts[ent_id];
        for i in 0..3 {
            if !e.velocity[i].is_finite() {
                e.velocity[i] = 0.0;
            }
            if !e.origin[i].is_finite() {
                e.origin[i] = 0.0;
            }
            if e.velocity[i] > mv {
                e.velocity[i] = mv;
            } else if e.velocity[i] < -mv {
                e.velocity[i] = -mv;
            }
        }
    }

    /// Port of `SV_MoveToss`.
    pub fn move_toss<H: Hooks>(
        &mut self,
        tossent: usize,
        _ignore: Option<usize>,
        hooks: &mut H,
    ) -> Trace {
        let mut trace = Trace::default();
        let (original_origin, original_velocity, original_angles, original_avelocity, gravity0, e_mins, e_maxs) = {
            let e = &self.edicts[tossent];
            (
                e.origin,
                e.velocity,
                e.angles,
                e.avelocity,
                e.gravity,
                e.mins,
                e.maxs,
            )
        };
        let gravity = gravity0 * self.game_gravity * 0.05;
        for _ in 0..200 {
            self.check_velocity(tossent);
            {
                let e = &mut self.edicts[tossent];
                e.velocity[2] -= gravity;
                for j in 0..3 {
                    e.angles[j] += 0.05 * e.avelocity[j];
                }
            }
            let (origin, velocity) = {
                let e = &self.edicts[tossent];
                (e.origin, e.velocity)
            };
            let movev = vscale(velocity, 0.05);
            let end = vadd(origin, movev);
            trace = self.sv_move(origin, e_mins, e_maxs, end, MOVE_NORMAL, Some(tossent), hooks);
            self.edicts[tossent].origin = trace.endpos;
            if trace.fraction < 1.0 {
                break;
            }
        }
        let e = &mut self.edicts[tossent];
        e.origin = original_origin;
        e.velocity = original_velocity;
        e.angles = original_angles;
        e.avelocity = original_avelocity;
        trace
    }

    // -----------------------------------------------------------------------
    // Lighting (SV_RunLightStyles / SV_SetLightStyle / SV_GetLightStyle /
    //            SV_RecursiveLightPoint / SV_LightForEntity)
    // -----------------------------------------------------------------------

    /// Port of `SV_RunLightStyles`.
    pub fn run_light_styles(&mut self) {
        let scale = self.lighting_modulate;
        let ft = self.frame_time;
        for ls in self.lightstyles.iter_mut() {
            ls.time += ft;
            if ls.length == 0 {
                ls.value = scale;
            } else if ls.length == 1 {
                ls.value = (ls.map[0] / 12.0) * scale;
            } else {
                let ofs = (ls.time * 10.0) as usize;
                ls.value = (ls.map[ofs % ls.length as usize] / 12.0) * scale;
            }
        }
    }

    /// Port of `SV_SetLightStyle`. Out-of-range style is guarded (C would
    /// write out of bounds).
    pub fn set_light_style(&mut self, style: i32, s: &str, f: f32) {
        if style < 0 || style >= MAX_LIGHTSTYLES as i32 {
            self.error(format!("SV_SetLightStyle: style {} out of range", style));
            return;
        }
        let idx = style as usize;
        {
            let ls = &mut self.lightstyles[idx];
            let bytes = s.as_bytes();
            let n = bytes.len().min(ls.pattern.len() - 1);
            ls.pattern = [0; 256];
            ls.pattern[..n].copy_from_slice(&bytes[..n]);
            ls.time = f;
            let j = s.len();
            ls.length = j as i32;
            for k in 0..j.min(256) {
                ls.map[k] = (bytes[k].wrapping_sub(b'a')) as f32;
            }
        }
        if !self.server_active {
            return;
        }
        let pattern = self.lightstyles[idx].pattern_str();
        self.reliable_lightstyles.push(LightStyleMsg {
            style: style as u8,
            pattern,
            time: f,
        });
    }

    /// Port of `SV_GetLightStyle`. C Host_Errors for style >= MAX (panic
    /// here mirrors that); negative clamps to 0.
    pub fn get_light_style(&self, style: i32) -> String {
        let style = if style < 0 { 0 } else { style };
        if style as usize >= MAX_LIGHTSTYLES {
            panic!("SV_GetLightStyle: style: {} >= {}", style, MAX_LIGHTSTYLES);
        }
        self.lightstyles[style as usize].pattern_str()
    }

    /// Port of `SV_RecursiveLightPoint` (static in C; `sv_pointColor` is
    /// `self.point_color`, lightstyle values from `self.lightstyles`).
    pub fn recursive_light_point(
        &mut self,
        model: &Model,
        child: NodeChild,
        start: Vec3,
        end: Vec3,
    ) -> bool {
        let ni = match child {
            NodeChild::Node(n) => n,
            NodeChild::Leaf(_) => return false,
        };
        let node = &model.tree.nodes[ni];
        if node.contents < 0 {
            return false;
        }
        let plane = &model.tree.planes[node.plane_idx];
        let (front, back) = if plane.r#type < 3 {
            let t = plane.r#type as usize;
            (start[t] - plane.dist, end[t] - plane.dist)
        } else {
            (plane.diff(start), plane.diff(end))
        };
        let side = (front < 0.0) as usize;
        if (back < 0.0) == (side == 1) {
            let c = node.children[side];
            return self.recursive_light_point(model, c, start, end);
        }
        let frac = front / (front - back);
        let mid = vector_lerp(start, frac, end);
        let c_side = node.children[side];
        if self.recursive_light_point(model, c_side, start, mid) {
            return true;
        }
        if (back < 0.0) == (side == 1) {
            return false;
        }
        // check impact on this node
        let lms = self.lm_sample_size;
        for i in 0..node.numsurfaces as usize {
            let si = node.firstsurface as usize + i;
            let surf = &model.surfaces[si];
            if surf.flags & SURF_DRAWTILED != 0 {
                continue;
            }
            let tex = match &surf.texinfo {
                Some(t) => t,
                None => continue,
            };
            let s_raw =
                dot(mid, [tex.vecs[0][0], tex.vecs[0][1], tex.vecs[0][2]]) + tex.vecs[0][3]
                    - surf.texturemins[0] as f32;
            let t_raw =
                dot(mid, [tex.vecs[1][0], tex.vecs[1][1], tex.vecs[1][2]]) + tex.vecs[1][3]
                    - surf.texturemins[1] as f32;
            if s_raw < 0.0 || s_raw > surf.extents[0] as f32 || t_raw < 0.0 || t_raw > surf.extents[1] as f32 {
                continue;
            }
            let s = (s_raw / lms) as i32;
            let t = (t_raw / lms) as i32;
            if surf.samples.is_empty() {
                return true;
            }
            self.point_color = VEC3_ORIGIN;
            let width = (surf.extents[0] as f32 / lms) as i32 + 1;
            let size = width * ((surf.extents[1] as f32 / lms) as i32 + 1);
            let base = (t * width + s).max(0) as usize;
            let mut lm_idx = base;
            for map in 0..MAXLIGHTMAPS {
                let sty = surf.styles[map];
                if sty == 255 {
                    break;
                }
                let scale = self.lightstyles[sty as usize].value;
                if let Some(lm) = surf.samples.get(lm_idx) {
                    self.point_color[0] += lm.r as f32 * scale;
                    self.point_color[1] += lm.g as f32 * scale;
                    self.point_color[2] += lm.b as f32 * scale;
                }
                lm_idx += size.max(0) as usize;
            }
            return true;
        }
        let c_back = node.children[side ^ 1];
        self.recursive_light_point(model, c_back, mid, end)
    }

    /// Port of `SV_LightForEntity`.
    pub fn light_for_entity(&mut self, ent_id: Option<usize>) -> i32 {
        let ent_id = match ent_id {
            None => return 0,
            Some(i) => i,
        };
        let (effects, flags, light_level, origin) = {
            let e = &self.edicts[ent_id];
            (e.effects, e.flags, e.light_level, e.origin)
        };
        let has_lightdata = self
            .model(self.world_model as i32)
            .map(|m| m.has_lightdata)
            .unwrap_or(false);
        if effects & EF_FULLBRIGHT != 0 || !has_lightdata {
            return 255;
        }
        if flags & FL_CLIENT != 0 {
            return light_level;
        }
        let mut start = origin;
        let mut end = origin;
        if effects & EF_INVLIGHT != 0 {
            end[2] = start[2] + self.world_size[2];
        } else {
            end[2] = start[2] - self.world_size[2];
            let _ = &mut start;
        }
        self.point_color = [1.0, 1.0, 1.0];
        if let Some(model) = self.model(self.world_model as i32).cloned() {
            if !model.tree.nodes.is_empty() {
                self.recursive_light_point(&model, NodeChild::Node(0), start, end);
            }
        }
        vector_avg(self.point_color) as i32
    }
}

// ===========================================================================
// Tests
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn box_model(mins: Vec3, maxs: Vec3) -> Model {
        let mut m = Model {
            mod_type: ModType::Brush,
            ..Default::default()
        };
        m.hulls = vec![
            hull_for_box(mins, maxs),
            hull_for_box(mins, maxs),
            hull_for_box(mins, maxs),
            hull_for_box(mins, maxs),
        ];
        for h in m.hulls.iter_mut() {
            h.clip_mins = mins;
            h.clip_maxs = maxs;
        }
        // hull 0 clip_mins is the zero offset in these synthetic models
        // (mirrors point-hull usage in SV_HullForBsp).
        m.hulls[0].clip_mins = VEC3_ORIGIN;
        m.mins = mins;
        m.maxs = maxs;
        m
    }

    fn world_edict(modelindex: i32) -> Edict {
        Edict {
            id: 0,
            free: false,
            solid: SOLID_BSP,
            movetype: MOVETYPE_PUSH,
            modelindex,
            ..Default::default()
        }
    }

    #[test]
    fn box_hull_init_structure() {
        let h = init_box_hull();
        assert_eq!(h.firstclipnode, 0);
        assert_eq!(h.lastclipnode, 5);
        for i in 0..6 {
            assert_eq!(h.clipnodes[i].planenum, i as i32);
            assert_eq!(h.planes[i].r#type as usize, i >> 1);
            let side = i & 1;
            assert_eq!(h.clipnodes[i].children[side], CONTENTS_EMPTY);
            let expect = if i != 5 { (i + 1) as i32 } else { CONTENTS_SOLID };
            assert_eq!(h.clipnodes[i].children[side ^ 1], expect);
        }
    }

    #[test]
    fn box_hull_point_contents_and_trace() {
        // 32^3 box centred on origin: inside is solid, outside empty.
        let hull = hull_for_box([-16.0; 3], [16.0; 3]);
        assert_eq!(pm_hull_point_contents(Some(&hull), 0, [0.0; 3]), CONTENTS_SOLID);
        assert_eq!(pm_hull_point_contents(Some(&hull), 0, [100.0; 3]), CONTENTS_EMPTY);
        assert_eq!(pm_hull_point_contents(None, 0, [0.0; 3]), CONTENTS_NONE);

        let w = SvWorld::new();
        let mut tr = Trace {
            fraction: 1.0,
            allsolid: true,
            ..Default::default()
        };
        let hit = w.recursive_hull_check(
            &hull, 0, 0.0, 1.0, [-100.0, 0.0, 0.0], [100.0, 0.0, 0.0], &mut tr,
        );
        assert!(!hit);
        assert!(tr.fraction < 1.0 && tr.fraction > 0.0);
        assert!((tr.endpos[0] - (-16.0)).abs() < 1.0, "endpos={:?}", tr.endpos);
        assert!(!tr.allsolid);
        assert!(!tr.startsolid);
    }

    #[test]
    fn recursive_hull_check_start_solid_and_miss() {
        let hull = hull_for_box([-16.0; 3], [16.0; 3]);
        let w = SvWorld::new();
        // fully inside -> startsolid
        let mut tr = Trace {
            fraction: 1.0,
            allsolid: true,
            ..Default::default()
        };
        let r = w.recursive_hull_check(&hull, 0, 0.0, 1.0, [0.0; 3], [1.0, 0.0, 0.0], &mut tr);
        assert!(r);
        assert!(tr.startsolid);
        // fully outside, parallel miss
        let mut tr2 = Trace {
            fraction: 1.0,
            allsolid: true,
            ..Default::default()
        };
        let r2 = w.recursive_hull_check(
            &hull, 0, 0.0, 1.0, [-100.0, 100.0, 0.0], [100.0, 100.0, 0.0], &mut tr2,
        );
        assert!(r2);
        assert!(tr2.inopen);
        assert!(!tr2.allsolid);
        // bad node -> false, no panic
        let mut tr3 = Trace::default();
        assert!(!w.recursive_hull_check(&hull, 99, 0.0, 1.0, [0.0; 3], [1.0; 3], &mut tr3));
    }

    #[test]
    fn studio_player_blend_branches() {
        let seq = SeqDesc {
            blendstart: [10.0, 0.0],
            blendend: [20.0, 0.0],
        };
        // below range: pitch 1 -> blend 3 < 10
        let (mut b, mut p) = (0i32, 1.0f32);
        studio_player_blend(&seq, &mut b, &mut p);
        assert_eq!(b, 0);
        assert!((p - (1.0 - 10.0 / 3.0)).abs() < 1e-6);
        // above range: pitch 10 -> blend 30 > 20
        let (mut b, mut p) = (0i32, 10.0f32);
        studio_player_blend(&seq, &mut b, &mut p);
        assert_eq!(b, 255);
        // inside: pitch 5 -> blend 15, pitch zeroed, blend = 255*(15-10)/10=127
        let (mut b, mut p) = (0i32, 5.0f32);
        studio_player_blend(&seq, &mut b, &mut p);
        assert_eq!(b, 127);
        assert_eq!(p, 0.0);
        // degenerate range < 0.1 -> 127
        let seq2 = SeqDesc {
            blendstart: [10.0, 0.0],
            blendend: [10.05, 0.0],
        };
        let (mut b, mut p) = (0i32, 3.34f32);
        studio_player_blend(&seq2, &mut b, &mut p);
        // blend = (3.34*3)=10.02 as i32 = 10, inside -> 127
        assert_eq!(b, 127);
    }

    #[test]
    fn hull_for_bsp_selection_rules() {
        let mut model = box_model([-32.0; 3], [32.0; 3]);
        model.hulls[0].clip_mins = [0.0; 3];
        model.hulls[1].clip_mins = [-16.0; 3];
        model.hulls[2].clip_mins = [-32.0; 3];
        model.hulls[3].clip_mins = [-16.0, -16.0, -16.0];
        // HL style: size.x <= 8 -> hull 0, offset = clip_mins (no -mins)
        let (hn, off) = hull_for_bsp_select(&model, &[[64.0; 3]; 4], 0, SOLID_BSP, [0.0; 3], [8.0, 8.0, 8.0]);
        assert_eq!(hn, 0);
        assert_eq!(off, [0.0; 3]);
        // HL style: size.x<=36 && size.z<=36 -> hull 3
        let (hn, off) = hull_for_bsp_select(&model, &[[64.0; 3]; 4], 0, SOLID_BSP, [-16.0; 3], [16.0, 16.0, 16.0]);
        assert_eq!(hn, 3);
        assert_eq!(off, [0.0; 3]); // clip_mins - mins = -16 - -16
        // HL style: size.x > 36 -> hull 2
        let (hn, _) = hull_for_bsp_select(&model, &[[64.0; 3]; 4], 0, SOLID_BSP, [0.0; 3], [100.0, 8.0, 8.0]);
        assert_eq!(hn, 2);
        // Quake style: size.x < 3 -> hull 0
        let (hn, _) = hull_for_bsp_select(&model, &[[64.0; 3]; 4], 1, SOLID_BSP, [0.0; 3], [2.0; 3]);
        assert_eq!(hn, 0);
        // Quake style: size.x <= 32 -> hull 1
        let (hn, _) = hull_for_bsp_select(&model, &[[64.0; 3]; 4], 1, SOLID_BSP, [0.0; 3], [32.0, 4.0, 4.0]);
        assert_eq!(hn, 1);
        // liquid model non-trigger forces hull 0
        model.flags = MODEL_LIQUID;
        let (hn, _) = hull_for_bsp_select(&model, &[[64.0; 3]; 4], 0, SOLID_BBOX, [0.0; 3], [100.0; 3]);
        assert_eq!(hn, 0);
    }

    #[test]
    fn hull_auto_select_picks_closest_avg() {
        let mut model = box_model([-32.0; 3], [32.0; 3]);
        model.hulls[1].clip_mins = [-16.0; 3];
        let sizes = [[1.0; 3], [32.0; 3], [64.0; 3], [128.0; 3]];
        // size avg 32 -> hull 1 (diff 0); offset = clip_mins - mins
        let (hn, off) = hull_auto_select(&model, &sizes, [-16.0; 3], [32.0; 3]);
        assert_eq!(hn, 1);
        assert_eq!(off, [0.0; 3]);
        // hull 0 offset is bare clip_mins
        let (_hn0, off0) = hull_auto_select(&model, &sizes, [5.0; 3], [1.0; 3]);
        assert_eq!(off0, model.hulls[0].clip_mins);
    }

    fn simple_world() -> SvWorld {
        let mut w = SvWorld::new();
        let wm = box_model([-1024.0; 3], [1024.0; 3]);
        w.models = vec![Some(wm)];
        w.world_model = 0;
        w.edicts = vec![world_edict(0)];
        w.clear_world();
        w
    }

    #[test]
    fn area_tree_and_link_unlink() {
        let mut w = simple_world();
        // depth 4 -> 2^5-1 = 31 nodes
        assert_eq!(w.areanodes.len(), 31);
        assert!(w.areanodes.len() <= AREA_NODES);
        let e = Edict {
            id: 1,
            free: false,
            solid: SOLID_BBOX,
            modelindex: 0,
            origin: [10.0; 3],
            mins: [-16.0; 3],
            maxs: [16.0; 3],
            ..Default::default()
        };
        w.edicts.push(e);
        let mut hooks = NoHooks;
        w.link_edict(1, false, &mut hooks);
        assert!(w.edicts[1].area_node.is_some());
        let node = w.edicts[1].area_node.unwrap();
        assert!(w.areanodes[node].solid_edicts.contains(&1));
        // abs box set by link
        assert_eq!(w.edicts[1].absmin, [-6.0; 3]);
        w.unlink_edict(1);
        assert!(w.edicts[1].area_node.is_none());
        assert!(!w.areanodes[node].solid_edicts.contains(&1));
        // non-solid with empty skin is not linked
        w.edicts[1].solid = SOLID_NOT;
        w.edicts[1].skin = CONTENTS_EMPTY;
        w.link_edict(1, false, &mut hooks);
        assert!(w.edicts[1].area_node.is_none());
        // water (skin < EMPTY) goes to water list
        w.edicts[1].skin = CONTENTS_WATER;
        w.link_edict(1, false, &mut hooks);
        let node = w.edicts[1].area_node.unwrap();
        assert!(w.areanodes[node].water_edicts.contains(&1));
    }

    #[test]
    fn touch_links_fires_for_brushtrigger_overlap() {
        let mut w = simple_world();
        // trigger brush: solid box model, edict at origin
        w.models.push(Some(box_model([-32.0; 3], [32.0; 3]))); // idx 1
        let trig = Edict {
            id: 1,
            free: false,
            solid: SOLID_TRIGGER,
            modelindex: 1,
            origin: [0.0; 3],
            mins: [-32.0; 3],
            maxs: [32.0; 3],
            ..Default::default()
        };
        let toucher = Edict {
            id: 2,
            free: false,
            solid: SOLID_BBOX,
            modelindex: 0,
            origin: [8.0, 0.0, 0.0],
            mins: [-16.0; 3],
            maxs: [16.0; 3],
            ..Default::default()
        };
        w.edicts.push(trig);
        w.edicts.push(toucher);
        let mut hooks = NoHooks;
        w.link_edict(1, false, &mut hooks);
        w.link_edict(2, true, &mut hooks);
        assert!(w.touched.contains(&(1, 2)), "touched={:?}", w.touched);
        // far-away toucher does not fire
        w.touched.clear();
        w.edicts[2].origin = [500.0, 0.0, 0.0];
        w.link_edict(2, true, &mut hooks);
        assert!(w.touched.is_empty());
    }

    #[test]
    fn point_contents_world_and_water() {
        let mut w = simple_world();
        // inside world box hull (very large) -> EMPTY-ish: hull is solid
        // only inside [-1024,1024]; origin is inside -> SOLID from hull0.
        let cont = w.point_contents([0.0; 3]);
        assert_eq!(cont, CONTENTS_SOLID);
        let cont_out = w.point_contents([5000.0; 3]);
        assert_eq!(cont_out, CONTENTS_EMPTY);
    }

    #[test]
    fn sv_move_hits_world_wall() {
        let mut w = SvWorld::new();
        // world model: solid box hull in [-16,16]; walls are hull-exterior.
        // Use box hull as world hull0: inside solid, outside empty.
        // Trace from outside (-100,0,0) to inside (0,0,0) hits face x=-16.
        let wm = box_model([-16.0; 3], [16.0; 3]);
        w.models = vec![Some(wm)];
        w.world_model = 0;
        w.edicts = vec![world_edict(0)];
        w.clear_world();
        let mut hooks = NoHooks;
        let tr = w.sv_move(
            [-100.0, 0.0, 0.0],
            [0.0; 3],
            [0.0; 3],
            [100.0, 0.0, 0.0],
            MOVE_NORMAL,
            None,
            &mut hooks,
        );
        assert!(tr.fraction < 1.0 && tr.fraction > 0.0, "frac={}", tr.fraction);
        assert!((tr.endpos[0] - (-16.0)).abs() < 1.0);
        // free-space move (starts and ends outside, passes beside) -> 1.0
        let tr2 = w.sv_move(
            [-100.0, 100.0, 0.0],
            [0.0; 3],
            [0.0; 3],
            [100.0, 100.0, 0.0],
            MOVE_NORMAL,
            None,
            &mut hooks,
        );
        assert_eq!(tr2.fraction, 1.0);
        assert!(!tr2.allsolid || tr2.inopen);
    }

    #[test]
    fn move_bounds_and_combine() {
        let (bmin, bmax) = world_move_bounds([0.0; 3], [-16.0; 3], [16.0; 3], [100.0, 0.0, 0.0]);
        assert_eq!(bmin[0], -17.0);
        assert_eq!(bmax[0], 117.0);
        assert_eq!(bmin[1], -17.0); // end == start on y -> else branch
        assert_eq!(bmax[1], 17.0);

        let mut clip = Trace {
            fraction: 1.0,
            allsolid: true,
            ..Default::default()
        };
        let hit = Trace {
            fraction: 0.5,
            ..Default::default()
        };
        let out = world_combine_traces(&mut clip, &hit, 7);
        assert_eq!(out.fraction, 0.5);
        assert_eq!(out.ent, Some(7));
        // startsolid preservation
        let mut clip2 = Trace {
            fraction: 0.9,
            startsolid: true,
            ..Default::default()
        };
        let hit2 = Trace {
            fraction: 0.1,
            startsolid: false,
            ..Default::default()
        };
        let out2 = world_combine_traces(&mut clip2, &hit2, 3);
        assert!(out2.startsolid);
        assert_eq!(out2.fraction, 0.1);
    }

    #[test]
    fn rank_and_current_mapping() {
        assert!(rank_for_contents(CONTENTS_LAVA) > rank_for_contents(CONTENTS_WATER));
        assert_eq!(rank_for_contents(42), 13);
        // CONTENTS_CURRENT_* map to WATER in SV_PointContents: exercise via
        // a water edict whose skin is CURRENT_0 inside a big world.
        let mut w = simple_world();
        w.models.push(Some(box_model([-32.0; 3], [32.0; 3])));
        let water = Edict {
            id: 1,
            free: false,
            solid: SOLID_NOT,
            skin: CONTENTS_CURRENT_0,
            modelindex: 1,
            origin: [0.0; 3],
            mins: [-32.0; 3],
            maxs: [32.0; 3],
            ..Default::default()
        };
        w.edicts.push(water);
        let mut hooks = NoHooks;
        w.link_edict(1, false, &mut hooks);
        // world hull says SOLID at origin (inside big box) which outranks
        // current; use a point outside world hull but... world hull is
        // huge, so instead check true contents contains water path by
        // calling point_contents far away after shrinking world hull.
        // Simpler: directly verify mapping branch with a fresh small world.
        let mut w2 = SvWorld::new();
        let wm = box_model([-16.0; 3], [16.0; 3]);
        w2.models = vec![Some(wm), Some(box_model([-32.0; 3], [32.0; 3]))];
        w2.world_model = 0;
        w2.edicts = vec![world_edict(0)];
        w2.clear_world();
        let water2 = Edict {
            id: 1,
            free: false,
            solid: SOLID_NOT,
            skin: CONTENTS_CURRENT_0,
            modelindex: 1,
            origin: [100.0, 0.0, 0.0],
            mins: [-32.0; 3],
            maxs: [32.0; 3],
            ..Default::default()
        };
        w2.edicts.push(water2);
        w2.link_edict(1, false, &mut hooks);
        // point inside water box, outside world hull -> EMPTY base, water
        // link wins (rank CURRENT_0 > EMPTY), then mapped to WATER.
        assert_eq!(w2.point_contents([100.0, 0.0, 0.0]), CONTENTS_WATER);
        let _ = w;
    }

    #[test]
    fn box_on_plane_side_cases() {
        // axis plane x=0 type 0
        let p = Plane {
            normal: [1.0, 0.0, 0.0],
            dist: 0.0,
            r#type: 0,
            signbits: 0,
        };
        // box fully positive side -> dist <= emins -> 1
        assert_eq!(box_on_plane_side_macro([1.0; 3], [2.0; 3], &p), 1);
        // box fully negative -> 2
        assert_eq!(box_on_plane_side_macro([-2.0; 3], [-1.0; 3], &p), 2);
        // straddling -> 3
        assert_eq!(box_on_plane_side_macro([-1.0; 3], [1.0; 3], &p), 3);
        // general plane type>=3, normal (1,1,1)/.., signbits 0: dist1 uses maxs
        let p3 = Plane {
            normal: [1.0, 0.0, 0.0],
            dist: 5.0,
            r#type: 3,
            signbits: 0,
        };
        // box [0,10] straddles plane x=5 -> both sides
        assert_eq!(box_on_plane_side_macro([0.0; 3], [10.0; 3], &p3), 3);
        assert_eq!(box_on_plane_side_macro([10.0; 3], [20.0; 3], &p3), 1);
        assert_eq!(box_on_plane_side_macro([-10.0; 3], [0.0; 3], &p3), 2);
    }

    #[test]
    fn find_touched_leafs_and_visibility() {
        // tree: node0 (plane x=0) -> leaf1 (contents -3) | leaf2 (contents -1)
        let mut tree = BspTree::default();
        tree.leafs = vec![CONTENTS_SOLID, CONTENTS_WATER, CONTENTS_EMPTY];
        tree.planes = vec![Plane {
            normal: [1.0, 0.0, 0.0],
            dist: 0.0,
            r#type: 0,
            signbits: 0,
        }];
        tree.nodes = vec![BspNode {
            contents: 0,
            plane_idx: 0,
            children: [NodeChild::Leaf(2), NodeChild::Leaf(1)],
            firstsurface: 0,
            numsurfaces: 0,
        }];
        let mut w = SvWorld::new();
        w.edicts = vec![
            world_edict(0),
            Edict {
                id: 1,
                free: false,
                ..Default::default()
            },
        ];
        let mut head = -1i32;
        w.find_touched_leafs(&tree, NodeChild::Node(0), [-10.0; 3], [10.0; 3], 1, &mut head);
        assert_eq!(w.edicts[1].num_leafs, 2);
        assert!(w.edicts[1].leafnums.contains(&0));
        assert!(w.edicts[1].leafnums.contains(&1));
        assert_eq!(head, 0); // straddling node recorded
        // visibility: leafnum 0 visible bit set
        let mut last: Option<i32> = None;
        assert!(w.headnode_visible(&tree, NodeChild::Node(0), &[0b11], &mut last));
        assert_eq!(last, Some(1)); // child0 (leaf2 -> leafnum1) checked first
        let mut last2: Option<i32> = None;
        assert!(!w.headnode_visible(&tree, NodeChild::Node(0), &[0b00], &mut last2));
    }

    #[test]
    fn lightstyles_run_set_get() {
        let mut w = SvWorld::new();
        w.lighting_modulate = 2.0;
        w.frame_time = 0.1;
        w.set_light_style(3, "abc", 5.0);
        assert_eq!(w.lightstyles[3].length, 3);
        assert_eq!(w.lightstyles[3].map[0], 0.0); // 'a'-'a'
        assert_eq!(w.lightstyles[3].map[1], 1.0); // 'b'-'a'
        assert_eq!(w.lightstyles[3].time, 5.0);
        assert_eq!(w.get_light_style(3), "abc");
        assert_eq!(w.get_light_style(-5), "");
        // inactive server: no reliable message
        assert!(w.reliable_lightstyles.is_empty());
        w.server_active = true;
        w.set_light_style(3, "abc", 5.0);
        assert_eq!(w.reliable_lightstyles.len(), 1);
        assert_eq!(w.reliable_lightstyles[0].style, 3);
        // run: time 5.1, ofs=(5.1*10)=51, 51%3=0 -> map[0]/12*2 = 0
        w.run_light_styles();
        assert_eq!(w.lightstyles[3].value, 0.0);
        // length 0 style -> value = modulate
        w.lightstyles[4].length = 0;
        w.run_light_styles();
        assert_eq!(w.lightstyles[4].value, 2.0);
        // length 1
        w.lightstyles[5].length = 1;
        w.lightstyles[5].map[0] = 12.0;
        w.run_light_styles();
        assert_eq!(w.lightstyles[5].value, 2.0);
        // out of range guarded
        w.set_light_style(9999, "x", 0.0);
        assert!(!w.errors.is_empty());
    }

    #[test]
    fn light_for_entity_branches() {
        let mut w = simple_world();
        w.edicts.push(Edict {
            id: 1,
            free: false,
            effects: EF_FULLBRIGHT,
            ..Default::default()
        });
        assert_eq!(w.light_for_entity(Some(1)), 255);
        assert_eq!(w.light_for_entity(None), 0);
        // no lightdata -> 255
        w.edicts[1].effects = 0;
        assert_eq!(w.light_for_entity(Some(1)), 255);
        // client -> light_level (needs lightdata present to reach branch
        // only when flags has FL_CLIENT and lightdata exists)
        w.models[0].as_mut().unwrap().has_lightdata = true;
        w.edicts[1].flags = FL_CLIENT;
        w.edicts[1].light_level = 77;
        assert_eq!(w.light_for_entity(Some(1)), 77);
        // normal ent, no surfaces hit -> avg of (1,1,1) init = 1
        w.edicts[1].flags = 0;
        w.world_size = [100.0, 100.0, 100.0];
        assert_eq!(w.light_for_entity(Some(1)), 1);
    }

    #[test]
    fn recursive_light_point_samples_surface() {
        // single node, plane x=0, surface with one texel style 0 (=255 value reset? use set value)
        let mut model = Model {
            mod_type: ModType::Brush,
            has_lightdata: true,
            ..Default::default()
        };
        model.tree.planes = vec![Plane {
            normal: [1.0, 0.0, 0.0],
            dist: 0.0,
            r#type: 0,
            signbits: 0,
        }];
        model.tree.leafs = vec![CONTENTS_SOLID, CONTENTS_EMPTY, CONTENTS_EMPTY];
        model.tree.nodes = vec![BspNode {
            contents: 0,
            plane_idx: 0,
            children: [NodeChild::Leaf(2), NodeChild::Leaf(1)],
            firstsurface: 0,
            numsurfaces: 1,
        }];
        let mut tex = TexInfo::default();
        tex.vecs[0] = [1.0, 0.0, 0.0, 0.0];
        tex.vecs[1] = [0.0, 1.0, 0.0, 0.0];
        tex.texture_name = Some("brick".into());
        model.surfaces = vec![Surface {
            flags: 0,
            texinfo: Some(tex),
            texturemins: [0, 0],
            extents: [16, 16],
            styles: [0, 255, 255, 255],
            samples: vec![Color24 { r: 12, g: 24, b: 36 }],
        }];
        let mut w = SvWorld::new();
        w.lm_sample_size = 16.0;
        w.lightstyles[0].value = 1.0;
        // segment crosses x=0 at (0, 8, 0): s=0,t=8 -> sample 0
        let hit = w.recursive_light_point(
            &model,
            NodeChild::Node(0),
            [-10.0, 8.0, 0.0],
            [10.0, 8.0, 0.0],
        );
        assert!(hit);
        assert_eq!(w.point_color, [12.0, 24.0, 36.0]);
        // SURF_DRAWTILED surface is skipped -> falls through to back leaf
        let mut model2 = model.clone();
        model2.surfaces[0].flags = SURF_DRAWTILED;
        let hit2 = w.recursive_light_point(
            &model2,
            NodeChild::Node(0),
            [-10.0, 8.0, 0.0],
            [10.0, 8.0, 0.0],
        );
        assert!(!hit2);
    }

    #[test]
    fn trace_surface_and_texture() {
        let mut model = Model {
            mod_type: ModType::Brush,
            ..Default::default()
        };
        model.tree.planes = vec![Plane {
            normal: [1.0, 0.0, 0.0],
            dist: 0.0,
            r#type: 0,
            signbits: 0,
        }];
        model.tree.leafs = vec![CONTENTS_SOLID, CONTENTS_EMPTY, CONTENTS_EMPTY];
        model.tree.nodes = vec![BspNode {
            contents: 0,
            plane_idx: 0,
            children: [NodeChild::Leaf(2), NodeChild::Leaf(1)],
            firstsurface: 0,
            numsurfaces: 1,
        }];
        let mut tex = TexInfo::default();
        tex.vecs[0] = [1.0, 0.0, 0.0, 0.0];
        tex.vecs[1] = [0.0, 1.0, 0.0, 0.0];
        tex.texture_name = Some("brick".into());
        model.surfaces = vec![Surface {
            texinfo: Some(tex),
            texturemins: [0, 0],
            extents: [16, 16],
            ..Default::default()
        }];
        model.hulls = vec![{
            let mut h = init_box_hull();
            h.firstclipnode = 0;
            h
        }];
        let mut w = SvWorld::new();
        w.models = vec![Some(model)];
        w.world_model = 0;
        w.edicts = vec![world_edict(0)];
        // crossing at (0,8,0) inside surface extents
        let s = w.trace_surface(0, [-10.0, 8.0, 0.0], [10.0, 8.0, 0.0]);
        assert_eq!(s, Some(0));
        assert_eq!(
            w.trace_texture(0, [-10.0, 8.0, 0.0], [10.0, 8.0, 0.0]),
            Some("brick".to_string())
        );
        // crossing outside extents (y=100) -> None
        assert_eq!(w.trace_surface(0, [-10.0, 100.0, 0.0], [10.0, 100.0, 0.0]), None);
    }

    #[test]
    fn move_toss_restores_state_and_hits() {
        let mut w = SvWorld::new();
        let wm = box_model([-16.0; 3], [16.0; 3]);
        w.models = vec![Some(wm)];
        w.world_model = 0;
        w.edicts = vec![world_edict(0)];
        w.clear_world();
        w.game_gravity = 800.0;
        let toss = Edict {
            id: 1,
            free: false,
            solid: SOLID_BBOX,
            modelindex: 0,
            origin: [-100.0, 0.0, 0.0],
            velocity: [1000.0, 0.0, 0.0],
            gravity: 1.0,
            mins: [0.0; 3],
            maxs: [0.0; 3],
            ..Default::default()
        };
        w.edicts.push(toss);
        let mut hooks = NoHooks;
        let tr = w.move_toss(1, None, &mut hooks);
        assert!(tr.fraction < 1.0);
        // state restored
        assert_eq!(w.edicts[1].origin, [-100.0, 0.0, 0.0]);
        assert_eq!(w.edicts[1].velocity, [1000.0, 0.0, 0.0]);
    }

    #[test]
    fn test_entity_position_inside_wall() {
        let mut w = SvWorld::new();
        let wm = box_model([-16.0; 3], [16.0; 3]);
        w.models = vec![Some(wm)];
        w.world_model = 0;
        w.edicts = vec![world_edict(0)];
        w.clear_world();
        w.edicts.push(Edict {
            id: 1,
            free: false,
            solid: SOLID_BBOX,
            modelindex: 0,
            origin: [0.0; 3], // inside solid world hull
            ..Default::default()
        });
        let mut hooks = NoHooks;
        assert!(w.test_entity_position(1, None, &mut hooks));
        w.edicts[1].origin = [100.0, 0.0, 0.0];
        assert!(!w.test_entity_position(1, None, &mut hooks));
    }

    #[test]
    fn studio_hull_fallback_and_hook() {
        struct StudioHook;
        impl Hooks for StudioHook {
            fn studio_hulls(
                &mut self,
                _ent: usize,
                _f: i32,
                _s: i32,
                _a: Vec3,
                _o: Vec3,
                _size: Vec3,
                _c: [u8; 4],
                _b: [u8; 2],
            ) -> Option<Vec<Hull>> {
                Some(vec![hull_for_box([-8.0; 3], [8.0; 3])])
            }
        }
        let mut w = SvWorld::new();
        let mut sm = Model {
            mod_type: ModType::Studio,
            flags: STUDIO_TRACE_HITBOX,
            ..Default::default()
        };
        sm.hulls = vec![hull_for_box([-16.0; 3], [16.0; 3])];
        w.models = vec![Some(sm)];
        w.edicts = vec![
            world_edict(0),
            Edict {
                id: 1,
                free: false,
                solid: SOLID_BBOX,
                modelindex: 0,
                flags: FL_CLIENT,
                ..Default::default()
            },
        ];
        let mut nh = NoHooks;
        let (hulls, _off) = w.hull_for_studio_model(1, [0.0; 3], [0.0; 3], &mut nh);
        // point trace for client with clienttrace==0 -> bbox fallback, 1 hull
        assert_eq!(hulls.len(), 1);
        assert_eq!(hulls[0].planes.len(), 6);
        let mut sh = StudioHook;
        let (hulls2, _off2) = w.hull_for_studio_model(1, [-16.0; 3], [16.0; 3], &mut sh);
        assert_eq!(hulls2.len(), 1);
        // hook hull planes dist = 8 (maxs) proves hook hull was used
        assert_eq!(hulls2[0].planes[0].dist, 8.0);
    }

    #[test]
    fn check_velocity_clamps_and_nans() {
        let mut w = SvWorld::new();
        w.max_velocity = 100.0;
        w.edicts = vec![
            world_edict(0),
            Edict {
                id: 1,
                free: false,
                velocity: [500.0, f32::NAN, -500.0],
                ..Default::default()
            },
        ];
        w.check_velocity(1);
        assert_eq!(w.edicts[1].velocity[0], 100.0);
        assert_eq!(w.edicts[1].velocity[1], 0.0);
        assert_eq!(w.edicts[1].velocity[2], -100.0);
    }

    #[test]
    fn matrix_from_entity_yaw_and_itransform() {
        // yaw 90deg: local +x maps to world -y-ish per C matrix layout;
        // ITransform of the rotated point must round-trip.
        let angles = [0.0, 90.0, 0.0];
        let origin = [10.0, 20.0, 30.0];
        let m = matrix_create_from_entity(angles, origin, 1.0);
        // point at origin -> local origin
        assert_eq!(matrix_vector_itransform(&m, origin), [0.0; 3]);
        // inverse of (origin + R * p) == p for R rows: use matrix rows:
        // world = p0*row0[0..3]... round trip via manual forward:
        let p = [3.0, -2.0, 5.0];
        let world = [
            p[0] * m[0][0] + p[1] * m[0][1] + p[2] * m[0][2] + m[0][3],
            p[0] * m[1][0] + p[1] * m[1][1] + p[2] * m[1][2] + m[1][3],
            p[0] * m[2][0] + p[1] * m[2][1] + p[2] * m[2][2] + m[2][3],
        ];
        let back = matrix_vector_itransform(&m, world);
        for i in 0..3 {
            assert!((back[i] - p[i]).abs() < 1e-4, "{:?} vs {:?}", back, p);
        }
        // check_angles exactness
        assert!(check_angles(90.0));
        assert!(check_angles(-270.0));
        assert!(!check_angles(45.0));
        assert!(!check_angles(0.0));
    }

    #[test]
    fn clip_to_links_monsterclip_and_owner_filters() {
        // WM world + a solid bbox edict in the path; MOVE_NOMONSTERS with
        // non-pushstep movetype must skip it, MOVE_NORMAL must hit it.
        let mut w = SvWorld::new();
        let mut wm = box_model([-10000.0; 3], [10000.0; 3]);
        // world hull0 sits far away so the trace starts in open space
        // (a huge solid world hull would startsolid and short-circuit
        // entity clipping, exactly as in C).
        wm.hulls = box_model([10000.0; 3], [10100.0; 3]).hulls;
        w.models = vec![Some(wm), Some(box_model([-32.0; 3], [32.0; 3]))];
        w.world_model = 0;
        w.edicts = vec![world_edict(0)];
        w.clear_world();
        let blocker = Edict {
            id: 1,
            free: false,
            solid: SOLID_BSP,
            movetype: MOVETYPE_PUSHSTEP,
            modelindex: 1,
            origin: [50.0, 0.0, 0.0],
            mins: [-32.0; 3],
            maxs: [32.0; 3],
            ..Default::default()
        };
        w.edicts.push(blocker);
        let mut hooks = NoHooks;
        w.link_edict(1, false, &mut hooks);
        // passee = world (id 0). Trace from (-100,0,0) size 0 to (100,0,0).
        let tr = w.sv_move(
            [-100.0, 0.0, 0.0],
            [0.0; 3],
            [0.0; 3],
            [100.0, 0.0, 0.0],
            MOVE_NORMAL,
            None,
            &mut hooks,
        );
        assert!(tr.fraction < 1.0, "expected hit on blocker, frac={}", tr.fraction);
        assert_eq!(tr.ent, Some(1));
        // MOVE_NOMONSTERS skips non-BSP-or-pushstep... blocker IS pushstep
        // BSP, so monsterclip branch: solid BSP + no FL_MONSTERCLIP on
        // either side -> still clipped (filter only skips when touch has
        // FL_MONSTERCLIP). Verify no-monsters still hits pushstep BSP:
        let tr2 = w.sv_move(
            [-100.0, 0.0, 0.0],
            [0.0; 3],
            [0.0; 3],
            [100.0, 0.0, 0.0],
            MOVE_NOMONSTERS,
            None,
            &mut hooks,
        );
        assert!(tr2.fraction < 1.0);
    }
}
