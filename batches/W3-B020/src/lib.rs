//! W3-B020: порт `engine/client/gl_rsurf.c` (4011 строк, Xash3D surface renderer).
//!
//! PASS 1. Реальная (data-producing) логика: цепные проходы по BSP, построение
//! полигона поверхности, коллинеарное упрощение, subdivision, анимация/рендом
//! тайлинга текстур, аллокатор световых карт (`LM_AllocBlock`), сборка
//! световой/делюкс-карты в байты, динамический свет, VBO-данные (вершины,
//! индексы-веер, dlight-цепочки), классификация `R_RenderBrushPoly`,
//! планирование `R_BlendLightmaps`, рекурсия по дереву мира, PVS-маркировка,
//! fog-цвет, ortho-грани top-view, парсинг `.dlit`.
//!
//! GL-вызовы — только через локальный трейт [`GlBackend`] (нейтральные
//! дефолты trait'а + [`NoopGl`], [`RecordingGl`] — запись вызовов для
//! тестов/SUMMARY, [`RealGl`] — настоящий OpenGL через FFI в libGL).
//! Чужие подсистемы (cull/sky/water/decals/mirror/mark-lights) — через
//! [`SurfaceHooks`]. Все исходные указатели/цепочки заменены индексами и
//! явными списками (см. SUMMARY.md, раздел NEEDS).
//!
//! DEDUP: минимальные BSP-типы ниже (`Plane`, `TextureDef`, `TexInfoDef`,
//! `Surface`, `ExtraSurf`, `Model`, `BspNode`/`BspLeaf`, `GlPoly`) — локальные
//! копии из `common/com_model.h` + `common/bspfile.h`; при слиянии заменить
//! центральными типами com_model, сохранив индексную адресацию текстур.

// ============================ константы (gl_local.h / com_model.h / bspfile.h) ============================

pub const BLOCK_SIZE_MAX: i32 = 1024;
pub const BLOCK_SIZE_DEFAULT: i32 = 128;
pub const MAX_TEXTURES: usize = 4096;
pub const MAX_LIGHTMAPS: usize = 256; // число GL-текстур световых карт
pub const MAXLIGHTMAPS: usize = 4; // LM_STYLES: стилей на поверхность
pub const SUBDIVIDE_SIZE: usize = 64;
pub const MAX_DLIGHTS: usize = 32;
pub const MAX_LIGHTSTYLES: usize = 256;
pub const MAX_MAP_LEAFS: usize = 32767;
pub const VERTEXSIZE: usize = 7;
pub const DECAL_VERTS_MAX: usize = 32;
pub const DECAL_VERTS_CUT: usize = 8;
pub const MAX_RENDER_DECALS: usize = 4096;
pub const MAX_MIRRORS: usize = 32;
pub const CONTENTS_SOLID: i32 = -2;
pub const EF_FULLBRIGHT: u32 = 1 << 27;
pub const Q1BSP_VERSION: i32 = 29;
pub const DELUXEMAP_VERSION: i32 = 1;
pub const USHRT_MAX: usize = u16::MAX as usize;
/// max световых проб на сторону в temp-буфере R_RenderBrushPoly/R_CheckLightMap (`132*132*4`).
pub const LM_TEMP_MAX: i32 = 132;

pub const SURF_NOCULL: u32 = 1 << 0;
pub const SURF_PLANEBACK: u32 = 1 << 1;
pub const SURF_DRAWSKY: u32 = 1 << 2;
pub const SURF_WATERCSG: u32 = 1 << 3;
pub const SURF_DRAWTURB: u32 = 1 << 4;
pub const SURF_DRAWTILED: u32 = 1 << 5;
pub const SURF_CONVEYOR: u32 = 1 << 6;
pub const SURF_UNDERWATER: u32 = 1 << 7;
pub const SURF_TRANSPARENT: u32 = 1 << 8;
pub const SURF_REFLECT: u32 = 1 << 31;
pub const LS_NONE: u8 = 0xFF;

pub const K_RENDER_NORMAL: i32 = 0;
pub const K_RENDER_TRANS_COLOR: i32 = 1;
pub const K_RENDER_TRANS_TEXTURE: i32 = 2;
pub const K_RENDER_GLOW: i32 = 3;
pub const K_RENDER_TRANS_ALPHA: i32 = 4;
pub const K_RENDER_TRANS_ADD: i32 = 5;

// ============================ ошибки ============================

#[derive(Debug, Clone, PartialEq)]
pub enum RsurfError {
    TooManyVerts(i32),
    AllocBlockFull,
    TextureAnimBroken,
    TextureAnimInfinite,
    InvalidDeluxe(&'static str),
    ChainCycle,
    SurfaceOutOfRange(usize),
    TextureOutOfRange(usize),
    ZeroTextureSize,
    NodeOutOfRange(usize),
    LeafOutOfRange(usize),
    DestTooSmall,
    EmptySamples,
    UnsupportedVbo,
    DepthLimit,
}

impl std::fmt::Display for RsurfError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RsurfError::TooManyVerts(n) => write!(f, "Mod_SubdividePolygon: too many vertexes on face ({n})"),
            RsurfError::AllocBlockFull => write!(f, "AllocBlock: full"),
            RsurfError::TextureAnimBroken => write!(f, "texture animation: broken loop"),
            RsurfError::TextureAnimInfinite => write!(f, "texture animation: infinite loop"),
            RsurfError::InvalidDeluxe(m) => write!(f, "deluxemap: {m}"),
            RsurfError::ChainCycle => write!(f, "surface chain cycle"),
            RsurfError::SurfaceOutOfRange(i) => write!(f, "surface index out of range: {i}"),
            RsurfError::TextureOutOfRange(i) => write!(f, "texture index out of range: {i}"),
            RsurfError::ZeroTextureSize => write!(f, "texture with zero size"),
            RsurfError::NodeOutOfRange(i) => write!(f, "node index out of range: {i}"),
            RsurfError::LeafOutOfRange(i) => write!(f, "leaf index out of range: {i}"),
            RsurfError::DestTooSmall => write!(f, "destination buffer too small"),
            RsurfError::EmptySamples => write!(f, "no lightmap samples"),
            RsurfError::UnsupportedVbo => write!(f, "VBO/multitexture unsupported (r_vbo=0)"),
            RsurfError::DepthLimit => write!(f, "BSP walk recursion depth limit"),
        }
    }
}
impl std::error::Error for RsurfError {}
pub type RsurfResult<T> = Result<T, RsurfError>;

// ============================ базовая математика (mathlib.h) ============================

pub type Vec2 = [f32; 2];
pub type Vec3 = [f32; 3];
pub type Vec4 = [f32; 4];

pub fn dot3(a: &Vec3, b: &Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn add3(a: &Vec3, b: &Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub3(a: &Vec3, b: &Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn vec_length(a: &Vec3) -> f32 {
    dot3(a, a).sqrt()
}
/// `VectorNormalize`: нулевой вектор остаётся нулевым.
pub fn normalize3(v: &mut Vec3) {
    let ilength = vec_length(v);
    if ilength != 0.0 {
        let s = 1.0 / ilength;
        v[0] *= s;
        v[1] *= s;
        v[2] *= s;
    }
}
pub fn normalized3(v: Vec3) -> Vec3 {
    let mut r = v;
    normalize3(&mut r);
    r
}
pub fn is_null3(v: &Vec3) -> bool {
    v[0] == 0.0 && v[1] == 0.0 && v[2] == 0.0
}
pub fn bound_f(low: f32, num: f32, high: f32) -> f32 {
    if num < low {
        low
    } else if num > high {
        high
    } else {
        num
    }
}
pub fn bound_i(low: i32, num: i32, high: i32) -> i32 {
    if num < low {
        low
    } else if num > high {
        high
    } else {
        num
    }
}

// ============================ DEDUP: минимальные BSP-типы ============================

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Color24 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}
impl Color24 {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

/// DEDUP: `mplane_t` (com_model.h). `signbits` считается вызывающим.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Plane {
    pub normal: Vec3,
    pub dist: f32,
    pub ty: u8,
    pub signbits: u8,
}
impl Plane {
    pub fn new(normal: Vec3, dist: f32, ty: u8) -> Self {
        let signbits = ((normal[0] < 0.0) as u8)
            | (((normal[1] < 0.0) as u8) << 1)
            | (((normal[2] < 0.0) as u8) << 2);
        Self {
            normal,
            dist,
            ty,
            signbits,
        }
    }
}
pub fn plane_diff(point: &Vec3, plane: &Plane) -> f32 {
    let d = if plane.ty < 3 {
        point[plane.ty as usize]
    } else {
        dot3(point, &plane.normal)
    };
    d - plane.dist
}
/// `BoxOnPlaneSide` (world.c): 1 = спереди, 2 = сзади, 3 = пересечение.
pub fn box_on_plane_side(emins: &Vec3, emaxs: &Vec3, p: &Plane) -> i32 {
    let (dist1, dist2) = match p.signbits {
        0 => (
            p.normal[0] * emaxs[0] + p.normal[1] * emaxs[1] + p.normal[2] * emaxs[2],
            p.normal[0] * emins[0] + p.normal[1] * emins[1] + p.normal[2] * emins[2],
        ),
        1 => (
            p.normal[0] * emins[0] + p.normal[1] * emaxs[1] + p.normal[2] * emaxs[2],
            p.normal[0] * emaxs[0] + p.normal[1] * emins[1] + p.normal[2] * emins[2],
        ),
        2 => (
            p.normal[0] * emaxs[0] + p.normal[1] * emins[1] + p.normal[2] * emaxs[2],
            p.normal[0] * emins[0] + p.normal[1] * emaxs[1] + p.normal[2] * emins[2],
        ),
        3 => (
            p.normal[0] * emins[0] + p.normal[1] * emins[1] + p.normal[2] * emaxs[2],
            p.normal[0] * emaxs[0] + p.normal[1] * emins[1] + p.normal[2] * emins[2],
        ),
        4 => (
            p.normal[0] * emaxs[0] + p.normal[1] * emaxs[1] + p.normal[2] * emins[2],
            p.normal[0] * emins[0] + p.normal[1] * emins[1] + p.normal[2] * emaxs[2],
        ),
        5 => (
            p.normal[0] * emins[0] + p.normal[1] * emins[1] + p.normal[2] * emins[2],
            p.normal[0] * emaxs[0] + p.normal[1] * emins[1] + p.normal[2] * emaxs[2],
        ),
        6 => (
            p.normal[0] * emaxs[0] + p.normal[1] * emins[1] + p.normal[2] * emaxs[2],
            p.normal[0] * emins[0] + p.normal[1] * emins[1] + p.normal[2] * emins[2],
        ),
        7 => (
            p.normal[0] * emins[0] + p.normal[1] * emins[1] + p.normal[2] * emins[2],
            p.normal[0] * emaxs[0] + p.normal[1] * emaxs[1] + p.normal[2] * emaxs[2],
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

/// DEDUP: `texture_t` (com_model.h) без полей указателей: цепочки — индексами.
#[derive(Debug, Clone, PartialEq)]
pub struct TextureDef {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub gl_texturenum: i32,
    pub anim_total: i32, // <0 — random tiling, 0 — нет анимации
    pub anim_min: i32,
    pub anim_max: i32,
    pub anim_next: Option<usize>,
    pub alternate_anims: Option<usize>,
    pub fb_texturenum: u16,
    pub dt_texturenum: u16,
    pub nm_texturenum: u16,
    pub xscale: f32, // gltexture_t detail scale (DEDUP: поле из gltexture, не texture_t)
    pub yscale: f32,
}
impl Default for TextureDef {
    fn default() -> Self {
        Self {
            name: String::new(),
            width: 64,
            height: 64,
            gl_texturenum: 0,
            anim_total: 0,
            anim_min: 0,
            anim_max: 0,
            anim_next: None,
            alternate_anims: None,
            fb_texturenum: 0,
            dt_texturenum: 0,
            nm_texturenum: 0,
            xscale: 1.0,
            yscale: 1.0,
        }
    }
}
impl TextureDef {
    pub fn new(name: &str, width: u32, height: u32, gl: i32) -> Self {
        Self {
            name: name.to_string(),
            width,
            height,
            gl_texturenum: gl,
            ..Default::default()
        }
    }
}

/// DEDUP: `mtexinfo_t`; `texture` — индекс в `Model::textures`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TexInfoDef {
    pub vecs: [[f32; 4]; 2],
    pub texture: Option<usize>,
    pub flags: i32,
}
impl Default for TexInfoDef {
    fn default() -> Self {
        Self {
            vecs: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]],
            texture: None,
            flags: 0,
        }
    }
}

/// Одна вершина `glpoly_t`: `[xyz, s, t, lm_s, lm_t]` (`VERTEXSIZE=7`).
pub type PolyVert = [f32; VERTEXSIZE];

/// DEDUP: `glpoly_t`. В C `next` — список subdivided-полигонов поверхности,
/// `chain` — проход DrawGLPolyChain; здесь оба списка слиты в `Vec<GlPoly>`
/// поверхности в порядке обхода (см. NEEDS).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GlPoly {
    pub flags: u32,
    pub verts: Vec<PolyVert>,
}
impl GlPoly {
    pub fn numverts(&self) -> usize {
        self.verts.len()
    }
}

/// DEDUP: `msurface_t`. Цепочки C (`texturechain`/`lightmapchain`) не хранятся
/// здесь — их держит [`SurfaceChains`] (указатель -> (модель, поверхность)).
/// `samples` (указатель) заменён на `samples_offset` в `Model::lightdata`.
#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    pub visframe: i32,
    pub plane: Plane,
    pub flags: u32,
    pub firstedge: i32,
    pub numedges: i32,
    pub texturemins: [i16; 2],
    pub extents: [i16; 2],
    pub light_s: i32,
    pub light_t: i32,
    pub polys: Vec<GlPoly>,
    pub texinfo: TexInfoDef,
    pub dlightframe: i32,
    pub dlightbits: u32,
    pub lightmaptexturenum: i32,
    pub styles: [u8; MAXLIGHTMAPS],
    pub cached_light: [i32; MAXLIGHTMAPS],
    pub samples_offset: usize,
    pub has_decals: bool,
}
impl Default for Surface {
    fn default() -> Self {
        Self {
            visframe: 0,
            plane: Plane::default(),
            flags: 0,
            firstedge: 0,
            numedges: 0,
            texturemins: [0, 0],
            extents: [0, 0],
            light_s: 0,
            light_t: 0,
            polys: Vec::new(),
            texinfo: TexInfoDef::default(),
            dlightframe: 0,
            dlightbits: 0,
            lightmaptexturenum: 0,
            styles: [LS_NONE; MAXLIGHTMAPS],
            cached_light: [0; MAXLIGHTMAPS],
            samples_offset: 0,
            has_decals: false,
        }
    }
}
impl Surface {
    /// Число стилей до терминального `255` (как циклы `styles[map] != 255`).
    pub fn num_styles(&self) -> usize {
        let mut n = 0;
        while n < MAXLIGHTMAPS && self.styles[n] != LS_NONE {
            n += 1;
        }
        n
    }
    pub fn texture_index(&self) -> Option<usize> {
        self.texinfo.texture
    }
}

/// DEDUP: `mextrasurf_t` (`SURF_INFO`): параллельный массив в модели.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ExtraSurf {
    pub mins: Vec3,
    pub maxs: Vec3,
    pub origin: Vec3,
    pub dlight_s: i32,
    pub dlight_t: i32,
    pub mirrortexturenum: i32,
}

/// DEDUP: `medge_t`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EdgeDef {
    pub v: [u16; 2],
}

/// DEDUP: `dlight_t` (сокр.).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DLight {
    pub origin: Vec3,
    pub radius: f32,
    pub minlight: f32,
    pub color: Color24,
    pub die: f32,
}

/// Ссылка на узел дерева: `mnode_t` в C одна структура с листом.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeRef {
    Node(usize),
    Leaf(usize),
}

/// DEDUP: `mnode_t` (арена вместо указателей).
#[derive(Debug, Clone, PartialEq)]
pub struct BspNode {
    pub contents: i32,
    pub visframe: i32,
    pub minmaxs: [f32; 6],
    pub parent: Option<usize>,
    pub plane: Plane,
    pub children: [NodeRef; 2],
    pub firstsurface: usize,
    pub numsurfaces: usize,
}
impl Default for BspNode {
    fn default() -> Self {
        Self {
            contents: 0,
            visframe: 0,
            minmaxs: [0.0; 6],
            parent: None,
            plane: Plane::default(),
            children: [NodeRef::Leaf(0), NodeRef::Leaf(0)],
            firstsurface: 0,
            numsurfaces: 0,
        }
    }
}

/// DEDUP: `mleaf_t` (арена). `firstmarksurface` — список индексов поверхностей.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BspLeaf {
    pub contents: i32,
    pub visframe: i32,
    pub minmaxs: [f32; 6],
    pub parent: Option<usize>,
    pub marksurfaces: Vec<usize>,
    pub has_efrags: bool,
}

/// DEDUP: `model_t` (только поля, нужные gl_rsurf.c).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Model {
    pub name: String,
    pub is_brush: bool,
    pub is_submodel: bool, // name[0]=='*' в C
    pub mins: Vec3,
    pub maxs: Vec3,
    pub radius: f32,
    pub surfaces: Vec<Surface>,
    pub extras: Vec<ExtraSurf>,
    pub textures: Vec<Option<TextureDef>>,
    pub vertexes: Vec<Vec3>,
    pub edges: Vec<EdgeDef>,
    pub surfedges: Vec<i32>,
    pub nodes: Vec<BspNode>,
    pub leafs: Vec<BspLeaf>,
    pub lightdata: Vec<Color24>,
    pub deluxedata: Option<Vec<Color24>>,
    pub has_lightdata: bool,
    pub firstmodelsurface: usize,
    pub nummodelsurfaces: usize,
}
impl Model {
    pub fn numtextures(&self) -> usize {
        self.textures.len()
    }
    pub fn surf_info(&self, idx: usize) -> ExtraSurf {
        self.extras.get(idx).copied().unwrap_or_default()
    }
    pub fn surf_info_mut(&mut self, idx: usize) -> &mut ExtraSurf {
        if idx >= self.extras.len() {
            self.extras.resize(idx + 1, ExtraSurf::default());
        }
        &mut self.extras[idx]
    }
    pub fn texture(&self, idx: Option<usize>) -> Option<&TextureDef> {
        idx.and_then(|i| self.textures.get(i)).and_then(|t| t.as_ref())
    }
    /// Позиции вершин грани со знаковой edge-декодировкой (GL_SubdivideSurface /
    /// GL_BuildPolygonFromSurface): `lindex>0` -> `edges[lindex].v[0]`,
    /// иначе `edges[-lindex].v[1]`.
    pub fn face_vertex_positions(&self, surf: &Surface) -> Vec<Vec3> {
        let mut out = Vec::with_capacity(surf.numedges.max(0) as usize);
        for i in 0..surf.numedges.max(0) {
            let se = surf.firstedge + i;
            let Some(&lindex) = self.surfedges.get(se as usize) else {
                continue;
            };
            let pos = if lindex > 0 {
                self.edges
                    .get(lindex as usize)
                    .and_then(|e| self.vertexes.get(e.v[0] as usize))
            } else {
                self.edges
                    .get((-lindex) as usize)
                    .and_then(|e| self.vertexes.get(e.v[1] as usize))
            };
            if let Some(p) = pos {
                out.push(*p);
            }
        }
        out
    }
    /// Срез сэмплов поверхности: `surf.samples` в C начинается с `lightofs`.
    pub fn surface_samples(&self, surf: &Surface) -> &[Color24] {
        if surf.samples_offset >= self.lightdata.len() {
            &[]
        } else {
            &self.lightdata[surf.samples_offset..]
        }
    }
    pub fn surface_deluxe(&self, surf: &Surface) -> &[Color24] {
        match &self.deluxedata {
            Some(d) if surf.samples_offset < d.len() => &d[surf.samples_offset..],
            _ => &[],
        }
    }
}

// ============================ ortho / top-view ============================

/// `world_orthocenter` / `world_orthohalf` (gl_rsurf.c:35-36).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OrthoBounds {
    pub center: Vec2,
    pub half: Vec2,
}
impl OrthoBounds {
    /// `Mod_SetOrthoBounds`: center=(max+min)/2, half=max-center (2D).
    pub fn set(&mut self, mins: &Vec2, maxs: &Vec2) {
        self.center = [(maxs[0] + mins[0]) * 0.5, (maxs[1] + mins[1]) * 0.5];
        self.half = [maxs[0] - self.center[0], maxs[1] - self.center[1]];
    }
}

/// `R_CullNodeTopView`: кул по пользовательскому прямоугольнику (scissor).
pub fn cull_node_top_view(minmaxs: &[f32; 6], ortho: &OrthoBounds) -> bool {
    let center: Vec3 = [
        (minmaxs[0] + minmaxs[3]) * 0.5,
        (minmaxs[1] + minmaxs[4]) * 0.5,
        (minmaxs[2] + minmaxs[5]) * 0.5,
    ];
    let half: Vec3 = [
        minmaxs[3] - center[0],
        minmaxs[4] - center[1],
        minmaxs[5] - center[2],
    ];
    let delta = [center[0] - ortho.center[0], center[1] - ortho.center[1]];
    let size = [half[0] + ortho.half[0], half[1] + ortho.half[1]];
    delta[0].abs() > size[0] || delta[1].abs() > size[1]
}

// ============================ BoundPoly ============================

/// `BoundPoly`: стартовые 99999/-99999, минимум/максимум по всем вершинам.
pub fn bound_poly(verts: &[Vec3]) -> (Vec3, Vec3) {
    let mut mins = [99999.0f32; 3];
    let mut maxs = [-99999.0f32; 3];
    for v in verts {
        for j in 0..3 {
            if v[j] < mins[j] {
                mins[j] = v[j];
            }
            if v[j] > maxs[j] {
                maxs[j] = v[j];
            }
        }
    }
    (mins, maxs)
}

// ============================ SubdividePolygon_r / GL_SubdivideSurface ============================

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubdivideCtx {
    pub block_size: i32,
    pub lm_sample_size: i32,
}
impl Default for SubdivideCtx {
    fn default() -> Self {
        Self {
            block_size: BLOCK_SIZE_DEFAULT,
            lm_sample_size: 16,
        }
    }
}

/// Текстовые+светокарточные координаты одной вершины (общий кусок
/// GL_BuildPolygonFromSurface и SubdividePolygon_r, не-TURB ветка).
/// Возвращает `(s, t, lm_s, lm_t)`.
pub fn surface_tex_coords(
    pos: &Vec3,
    surf: &Surface,
    tex_width: f32,
    tex_height: f32,
    ctx: &SubdivideCtx,
) -> (f32, f32, f32, f32) {
    let v = &surf.texinfo.vecs;
    let s0 = dot3(pos, &[v[0][0], v[0][1], v[0][2]]) + v[0][3];
    let t0 = dot3(pos, &[v[1][0], v[1][1], v[1][2]]) + v[1][3];
    let s = s0 / tex_width;
    let t = t0 / tex_height;
    let lm_den = (ctx.block_size * ctx.lm_sample_size) as f32;
    let half = (ctx.lm_sample_size >> 1) as f32;
    let lm_s = (s0 - surf.texturemins[0] as f32 + (surf.light_s * ctx.lm_sample_size) as f32 + half)
        / lm_den;
    let lm_t = (t0 - surf.texturemins[1] as f32 + (surf.light_t * ctx.lm_sample_size) as f32 + half)
        / lm_den;
    (s, t, lm_s, lm_t)
}

/// `SubdividePolygon_r` (рекурсивно). В C результат дописывается в голову
/// списка `warpface->polys` (prepend): здесь `out` получает полигоны в порядке
/// завершения рекурсии — вызывающий разворачивает, если нужен C-порядок.
pub fn subdivide_polygon_r(
    surf: &Surface,
    tex: Option<&TextureDef>,
    verts: &[Vec3],
    ctx: &SubdivideCtx,
    out: &mut Vec<GlPoly>,
) -> RsurfResult<()> {
    let numverts = verts.len() as i32;
    if numverts > (SUBDIVIDE_SIZE as i32 - 4) {
        return Err(RsurfError::TooManyVerts(numverts));
    }
    if verts.is_empty() {
        return Ok(());
    }
    let (mins, maxs) = bound_poly(verts);
    for axis in 0..3 {
        let mut m = (mins[axis] + maxs[axis]) * 0.5;
        m = SUBDIVIDE_SIZE as f32 * (m / SUBDIVIDE_SIZE as f32 + 0.5).floor();
        if maxs[axis] - m < 8.0 {
            continue;
        }
        if m - mins[axis] < 8.0 {
            continue;
        }
        // разрезать плоскостью `axis = m`
        let mut front: Vec<Vec3> = Vec::new();
        let mut back: Vec<Vec3> = Vec::new();
        for j in 0..verts.len() {
            let cur = verts[j];
            let next = verts[(j + 1) % verts.len()];
            let dj = cur[axis] - m;
            let dnext = next[axis] - m;
            if dj >= 0.0 {
                front.push(cur);
            }
            if dj <= 0.0 {
                back.push(cur);
            }
            if dj == 0.0 || dnext == 0.0 {
                continue;
            }
            if (dj > 0.0) != (dnext > 0.0) {
                let frac = dj / (dj - dnext);
                let clip = [
                    cur[0] + frac * (next[0] - cur[0]),
                    cur[1] + frac * (next[1] - cur[1]),
                    cur[2] + frac * (next[2] - cur[2]),
                ];
                front.push(clip);
                back.push(clip);
            }
        }
        subdivide_polygon_r(surf, tex, &front, ctx, out)?;
        subdivide_polygon_r(surf, tex, &back, ctx, out)?;
        return Ok(());
    }

    // лист: центральная точка + кольцо + повтор первой вершины (numverts+2)
    let is_turb = surf.flags & SURF_DRAWTURB != 0;
    let (tw, th) = match tex {
        Some(t) => {
            if !is_turb && (t.width == 0 || t.height == 0) {
                return Err(RsurfError::ZeroTextureSize);
            }
            (t.width as f32, t.height as f32)
        }
        None => (1.0, 1.0),
    };
    let v = &surf.texinfo.vecs;
    let mut total = [0.0f32; 3];
    let (mut total_s, mut total_t) = (0.0f32, 0.0f32);
    let (mut total_ls, mut total_lt) = (0.0f32, 0.0f32);
    let mut ring: Vec<PolyVert> = Vec::with_capacity(verts.len());
    for pos in verts {
        total = add3(&total, pos);
        let (s, t, lm_s, lm_t) = if is_turb {
            (
                dot3(pos, &[v[0][0], v[0][1], v[0][2]]),
                dot3(pos, &[v[1][0], v[1][1], v[1][2]]),
                0.0,
                0.0,
            )
        } else {
            surface_tex_coords(pos, surf, tw, th, ctx)
        };
        total_s += s;
        total_t += t;
        if !is_turb {
            total_ls += lm_s;
            total_lt += lm_t;
        }
        ring.push([pos[0], pos[1], pos[2], s, t, lm_s, lm_t]);
    }
    let div = 1.0 / verts.len() as f32;
    let mut center: PolyVert = [0.0; VERTEXSIZE];
    center[0] = total[0] * div;
    center[1] = total[1] * div;
    center[2] = total[2] * div;
    center[3] = total_s * div;
    center[4] = total_t * div;
    if !is_turb {
        center[5] = total_ls * div;
        center[6] = total_lt * div;
    }
    let first = ring[0];
    let mut out_verts = Vec::with_capacity(verts.len() + 2);
    out_verts.push(center);
    out_verts.extend(ring);
    out_verts.push(first);
    out.push(GlPoly {
        flags: surf.flags,
        verts: out_verts,
    });
    Ok(())
}

/// `GL_SubdivideSurface`: граничные вершины из surfedges -> SubdividePolygon_r.
pub fn gl_subdivide_surface(
    model: &Model,
    surf_idx: usize,
    ctx: &SubdivideCtx,
) -> RsurfResult<Vec<GlPoly>> {
    let surf = model
        .surfaces
        .get(surf_idx)
        .ok_or(RsurfError::SurfaceOutOfRange(surf_idx))?;
    let verts = model.face_vertex_positions(surf);
    let tex = surf.texture_index().and_then(|i| model.texture(Some(i))).cloned();
    let surf_clone = surf.clone();
    let mut out = Vec::new();
    subdivide_polygon_r(&surf_clone, tex.as_ref(), &verts, ctx, &mut out)?;
    Ok(out)
}

// ============================ GL_BuildPolygonFromSurface ============================

#[derive(Debug, Clone, PartialEq, Default)]
pub struct BuildPolygonOutcome {
    pub poly: Option<GlPoly>,
    pub n_colin_elim: usize,
}

/// `GL_BuildPolygonFromSurface` (без conveyor-ширины и Mem_Alloc).
/// `None` — как ранние `return` в C (уже построен / нет texinfo / нет текстуры).
/// Отличие: при `len<=2` коллинеарные точки не удаляются (в C цикл мог
/// вырождаться); при нулевых размерах текстуры — ошибка вместо деления на 0.
pub fn gl_build_polygon_from_surface(
    model: &Model,
    surf_idx: usize,
    keep_tjunctions: bool,
    ctx: &SubdivideCtx,
) -> RsurfResult<BuildPolygonOutcome> {
    let surf = model
        .surfaces
        .get(surf_idx)
        .ok_or(RsurfError::SurfaceOutOfRange(surf_idx))?;
    let mut outcome = BuildPolygonOutcome::default();
    if !surf.polys.is_empty() {
        return Ok(outcome);
    }
    let Some(tex_idx) = surf.texture_index() else {
        return Ok(outcome);
    };
    let Some(tex) = model.texture(Some(tex_idx)) else {
        return Ok(outcome);
    };
    if tex.width == 0 || tex.height == 0 {
        return Err(RsurfError::ZeroTextureSize);
    }
    let positions = model.face_vertex_positions(surf);
    let mut verts: Vec<PolyVert> = Vec::with_capacity(positions.len());
    for pos in &positions {
        let (s, t, lm_s, lm_t) =
            surface_tex_coords(pos, surf, tex.width as f32, tex.height as f32, ctx);
        verts.push([pos[0], pos[1], pos[2], s, t, lm_s, lm_t]);
    }
    // remove co-linear points (Ed): skip if gl_keeptjunctions or underwater
    if !keep_tjunctions && surf.flags & SURF_UNDERWATER == 0 {
        let mut i = 0usize;
        while i < verts.len() && verts.len() > 2 {
            let n = verts.len();
            let prev = verts[(i + n - 1) % n];
            let this = verts[i];
            let next = verts[(i + 1) % n];
            let v1 = normalized3(sub3(
                &[this[0], this[1], this[2]],
                &[prev[0], prev[1], prev[2]],
            ));
            let v2 = normalized3(sub3(
                &[next[0], next[1], next[2]],
                &[prev[0], prev[1], prev[2]],
            ));
            if (v1[0] - v2[0]).abs() <= 0.001
                && (v1[1] - v2[1]).abs() <= 0.001
                && (v1[2] - v2[2]).abs() <= 0.001
            {
                verts.remove(i);
                outcome.n_colin_elim += 1;
                continue; // retry: следующая вершина теперь на месте i
            }
            i += 1;
        }
    }
    outcome.poly = Some(GlPoly {
        flags: surf.flags,
        verts,
    });
    Ok(outcome)
}

// ============================ гамма (gamma.c, нужен для TextureToTexGamma) ============================

/// `BuildGammaTable` -> texgammatable: `255*pow(i/255, texGamma/gamma)`.
pub fn build_texture_gamma_table(gamma: f32, tex_gamma: f32) -> [u8; 256] {
    let g = bound_f(1.8, gamma, 7.0);
    let tg = bound_f(1.0, tex_gamma, 15.0);
    let g1 = tg * (1.0 / g);
    let mut table = [0u8; 256];
    for i in 0..256 {
        let inf = (255.0 * (i as f32 / 255.0).powf(g1)) as i32;
        table[i] = bound_i(0, inf, 255) as u8;
    }
    table
}
/// `TextureToTexGamma(b)` по готовой таблице.
pub fn texture_to_tex_gamma(table: &[u8; 256], b: u8) -> u32 {
    table[b as usize] as u32
}

// ============================ анимация текстур (индексами вместо указателей) ============================

fn tex_at(textures: &[Option<TextureDef>], idx: usize) -> RsurfResult<&TextureDef> {
    textures
        .get(idx)
        .and_then(|t| t.as_ref())
        .ok_or(RsurfError::TextureOutOfRange(idx))
}

/// `R_TextureRandomTiling`: `anim_total>=0` — как есть; иначе
/// `relative = abs(surfacenum) % abs(anim_total)`, проход по `anim_next`.
pub fn texture_random_tiling(
    textures: &[Option<TextureDef>],
    base_idx: usize,
    surfacenum: i32,
) -> RsurfResult<usize> {
    let base = tex_at(textures, base_idx)?;
    if base.anim_total >= 0 {
        return Ok(base_idx);
    }
    let relative = (surfacenum as i64).abs() % (base.anim_total as i64).abs();
    let mut cur = base_idx;
    let mut count = 0u32;
    loop {
        let t = tex_at(textures, cur)?;
        if t.anim_min as i64 <= relative && relative < t.anim_max as i64 {
            return Ok(cur);
        }
        cur = t.anim_next.ok_or(RsurfError::TextureAnimBroken)?;
        count += 1;
        if count > 100 {
            return Err(RsurfError::TextureAnimInfinite);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextureAnimCtx {
    pub time: f32,
    pub current_frame: i32,
    pub sky_sphere: bool,
    pub is_q1_bsp: bool,
}
impl Default for TextureAnimCtx {
    fn default() -> Self {
        Self {
            time: 0.0,
            current_frame: 0,
            sky_sphere: false,
            is_q1_bsp: false,
        }
    }
}

/// `R_TextureAnim`: `anim_total<0` — как есть; frame!=0 — alternate_anims;
/// скорость 10 (sky sphere/Q1) или 20; `relative=(int)(time*speed)%anim_total`.
pub fn texture_anim(
    textures: &[Option<TextureDef>],
    base_idx: usize,
    ctx: &TextureAnimCtx,
) -> RsurfResult<usize> {
    let base = tex_at(textures, base_idx)?;
    if base.anim_total < 0 {
        return Ok(base_idx);
    }
    let mut cur = base_idx;
    if ctx.current_frame != 0 {
        if let Some(alt) = base.alternate_anims {
            cur = alt;
        }
    }
    let cur_tex = tex_at(textures, cur)?;
    if cur_tex.anim_total == 0 {
        return Ok(cur);
    }
    let speed: i32 = if ctx.sky_sphere || ctx.is_q1_bsp { 10 } else { 20 };
    let relative = ((ctx.time * speed as f32) as i32) % cur_tex.anim_total;
    let mut count = 0u32;
    loop {
        let t = tex_at(textures, cur)?;
        if t.anim_min <= relative && relative < t.anim_max {
            return Ok(cur);
        }
        cur = t.anim_next.ok_or(RsurfError::TextureAnimBroken)?;
        count += 1;
        if count > 100 {
            return Err(RsurfError::TextureAnimInfinite);
        }
    }
}

/// `R_TextureAnimation`: диспетчер по знаку `anim_total`.
pub fn texture_animation(
    textures: &[Option<TextureDef>],
    base_idx: usize,
    surfacenum: i32,
    ctx: &TextureAnimCtx,
) -> RsurfResult<usize> {
    let base = tex_at(textures, base_idx)?;
    if base.anim_total < 0 {
        texture_random_tiling(textures, base_idx, surfacenum)
    } else {
        texture_anim(textures, base_idx, ctx)
    }
}

// ============================ световые карты: размеры ============================

/// `(extents/LM_SAMPLE_SIZE)+1` по каждой оси (целочисленное деление C).
pub fn sample_counts(extents: [i16; 2], lm_sample_size: i32) -> (i32, i32) {
    let lm = if lm_sample_size == 0 { 16 } else { lm_sample_size };
    (
        (extents[0] as i32) / lm + 1,
        (extents[1] as i32) / lm + 1,
    )
}
pub fn surface_sample_counts(surf: &Surface, lm_sample_size: i32) -> (i32, i32) {
    sample_counts(surf.extents, lm_sample_size)
}
/// Размер в сэмплах одного стиля: `smax*tmax`.
pub fn surface_sample_size(surf: &Surface, lm_sample_size: i32) -> usize {
    let (s, t) = surface_sample_counts(surf, lm_sample_size);
    (s.max(0) * t.max(0)) as usize
}

// ============================ LM_AllocBlock / LM_InitBlock (gllightmapstate_t) ============================

/// `gllightmapstate_t` (сокр.): аллокатор колонок + буферы текстур.
#[derive(Debug, Clone)]
pub struct LightmapState {
    pub allocated: Vec<i32>, // [BLOCK_SIZE_MAX]
    pub current_lightmap_texture: usize,
    pub lightmap_buffer: Vec<u8>,   // BLOCK_SIZE_MAX^2*4
    pub deluxemap_buffer: Vec<u8>,  // BLOCK_SIZE_MAX^2*4
    pub framecount: i32,
    pub visframecount: i32,
    pub n_colin_elim: usize,
}
impl Default for LightmapState {
    fn default() -> Self {
        Self {
            allocated: vec![0; BLOCK_SIZE_MAX as usize],
            current_lightmap_texture: 0,
            lightmap_buffer: vec![0; (BLOCK_SIZE_MAX * BLOCK_SIZE_MAX * 4) as usize],
            deluxemap_buffer: vec![0; (BLOCK_SIZE_MAX * BLOCK_SIZE_MAX * 4) as usize],
            framecount: 1,
            visframecount: 1,
            n_colin_elim: 0,
        }
    }
}
impl LightmapState {
    pub fn new() -> Self {
        Self::default()
    }
    /// `LM_InitBlock`.
    pub fn init_block(&mut self) {
        for v in self.allocated.iter_mut() {
            *v = 0;
        }
    }
    /// `LM_AllocBlock(w,h,&x,&y)` — точный порт цикла по колонкам: `best`
    /// обновляется каждым валидным окном, а `allocated>=best` обрывает окна
    /// (поэтому после окна с высотой 0 никакое окно не выигрывает; при
    /// занятых колонках поверхности стэкаются в тех же x на новой высоте).
    /// `block_size` — текущий `BLOCK_SIZE` (128 или 1024).
    pub fn alloc_block(&mut self, w: i32, h: i32, block_size: i32) -> Option<(i32, i32)> {
        let bs = block_size.clamp(1, BLOCK_SIZE_MAX);
        let mut best = bs;
        let mut best_x: i32 = 0;
        let mut found = false;
        let mut i = 0;
        while i < bs - w {
            let mut best2 = 0;
            let mut j = 0;
            while j < w {
                let col = self.allocated[(i + j) as usize];
                if col >= best {
                    break;
                }
                if col > best2 {
                    best2 = col;
                }
                j += 1;
            }
            if j == w {
                best_x = i;
                best = best2;
                found = true;
            }
            i += 1;
        }
        if !found || best + h > bs {
            return None;
        }
        for k in 0..w {
            self.allocated[(best_x + k) as usize] = best + h;
        }
        Some((best_x, best))
    }
    /// Высота занятой части блока (`LM_UploadDynamicBlock`/`LM_UploadBlock(true)`).
    pub fn block_height(&self, block_size: i32) -> i32 {
        let bs = block_size.clamp(1, BLOCK_SIZE_MAX) as usize;
        self.allocated[..bs].iter().copied().max().unwrap_or(0)
    }
    /// Смещение поверхности в буфере: `(light_t*BLOCK+light_s)*4`.
    pub fn buffer_offset(&self, light_s: i32, light_t: i32, block_size: i32) -> usize {
        ((light_t * block_size + light_s) * 4) as usize
    }
}

// ============================ GL: локальный трейт ============================

pub const TEX_LIGHTMAP: i32 = 6;
pub const XASH_TEXTURE0: i32 = 0;
pub const XASH_TEXTURE1: i32 = 1;
pub const XASH_TEXTURE2: i32 = 2;
pub const XASH_TEXTURE3: i32 = 3;
pub const XASH_TEXTURE4: i32 = 4;

/// Все GL-вызовы gl_rsurf.c проходят через этот трейт.
/// По умолчанию — нейтральные тела: void-методы — no-op,
/// `load_texture_internal` — `0` (нет текстуры); паник нет.
/// Реальные бэкенды: [`RealGl`] (FFI в libGL), [`RecordingGl`] (тесты),
/// [`NoopGl`] (пустой). Строковые cap/mode — имена вида `"GL_BLEND"`,
/// `"GL_MODULATE"`, `"GL_LEQUAL"` (как в C-вызовах этого файла).
pub trait GlBackend {
    fn fog_color(&mut self, _rgb: [f32; 3]) {}
    fn bind_texture(&mut self, _tmu: i32, _texnum: i32) {}
    fn select_texture(&mut self, _tmu: i32) {}
    fn tex_sub_image2d(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _pixels: &[u8]) {}
    fn load_texture_internal(&mut self, _name: &str, _width: i32, _height: i32, _pixels: &[u8]) -> i32 {
        0
    }
    fn set_texture_type(&mut self, _texnum: i32, _ty: i32) {}
    fn free_texture(&mut self, _texnum: i32) {}
    fn begin_polygon(&mut self) {}
    fn end_polygon(&mut self) {}
    fn tex_coord2f(&mut self, _s: f32, _t: f32) {}
    fn vertex3fv(&mut self, _v: [f32; 3]) {}
    fn enable(&mut self, _cap: &str) {}
    fn disable(&mut self, _cap: &str) {}
    fn blend_func(&mut self, _src: &str, _dst: &str) {}
    fn tex_env_mode(&mut self, _mode: &str) {}
    fn depth_mask(&mut self, _on: bool) {}
    fn depth_func(&mut self, _func: &str) {}
    fn color4f(&mut self, _r: f32, _g: f32, _b: f32, _a: f32) {}
    fn color4ub(&mut self, _r: u8, _g: u8, _b: u8, _a: u8) {}
    fn polygon_mode(&mut self, _mode: &str) {}
    fn bind_buffer(&mut self, _glindex: u32) {}
    fn delete_buffer(&mut self, _glindex: u32) {}
    fn draw_elements(&mut self, _indices: &[u16]) {}
}

/// Нейтральный пустой бэкенд: все методы — дефолты trait'а (no-op / `0`),
/// без паник. Для headless/тестов, где GL не нужен.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopGl;
impl GlBackend for NoopGl {}

/// Совместимый алиас старого имени: раньше `TodoGl` паниковал на каждом
/// вызове, теперь это та же нейтральная реализация [`NoopGl`].
pub type TodoGl = NoopGl;

// ---- реальный OpenGL FFI (libGL, стиль batches/W3-B003 RealGl) ----
//
// Контекст GL крейт НЕ создаёт — его делает интегратор; все вызовы идут в
// текущий контекст. Формат пикселей — `GL_RGBA`/`GL_UNSIGNED_BYTE`, как в C
// (`LM_UploadBlock`/`LM_UploadDynamicBlock` в gl_rsurf.c). Неизвестные
// строковые cap/mode/func — no-op (без паники): вызывающий код этого файла
// использует только перечисленные ниже имена.

use std::collections::HashMap;
use std::ffi::c_void;

type GlEnum = u32;
const GL_FOG_COLOR: GlEnum = 0x0B66;
const GL_TEXTURE_2D: GlEnum = 0x0DE1;
const GL_RGBA: GlEnum = 0x1908;
const GL_UNSIGNED_BYTE: GlEnum = 0x1401;
const GL_POLYGON: GlEnum = 0x0009;
const GL_TRIANGLES: GlEnum = 0x0004;
const GL_UNSIGNED_SHORT: GlEnum = 0x1403;
const GL_TEXTURE_ENV: GlEnum = 0x2300;
const GL_TEXTURE_ENV_MODE: GlEnum = 0x2200;
const GL_FRONT_AND_BACK: GlEnum = 0x0404;
const GL_ARRAY_BUFFER: GlEnum = 0x8892;
const GL_TEXTURE0: GlEnum = 0x84C0;
const GL_TEXTURE_MAG_FILTER: GlEnum = 0x2800;
const GL_TEXTURE_MIN_FILTER: GlEnum = 0x2801;
const GL_TEXTURE_WRAP_S: GlEnum = 0x2802;
const GL_TEXTURE_WRAP_T: GlEnum = 0x2803;
const GL_LINEAR: i32 = 0x2601;
const GL_CLAMP_TO_EDGE: i32 = 0x812F;

#[link(name = "GL")]
extern "C" {
    fn glFogfv(pname: GlEnum, params: *const f32);
    fn glActiveTexture(tex: GlEnum);
    fn glBindTexture(target: GlEnum, tex: u32);
    fn glTexSubImage2D(target: GlEnum, level: i32, x: i32, y: i32, w: i32, h: i32, format: GlEnum, ty: GlEnum, pixels: *const c_void);
    fn glGenTextures(n: i32, tex: *mut u32);
    fn glTexImage2D(target: GlEnum, level: i32, internal: i32, w: i32, h: i32, border: i32, format: GlEnum, ty: GlEnum, pixels: *const c_void);
    fn glTexParameteri(target: GlEnum, pname: GlEnum, param: i32);
    fn glDeleteTextures(n: i32, tex: *const u32);
    fn glBegin(mode: GlEnum);
    fn glEnd();
    fn glTexCoord2f(s: f32, t: f32);
    fn glVertex3fv(v: *const f32);
    fn glEnable(cap: GlEnum);
    fn glDisable(cap: GlEnum);
    fn glBlendFunc(src: GlEnum, dst: GlEnum);
    fn glTexEnvf(target: GlEnum, pname: GlEnum, param: f32);
    fn glDepthMask(on: u8);
    fn glDepthFunc(func: GlEnum);
    fn glColor4f(r: f32, g: f32, b: f32, a: f32);
    fn glColor4ub(r: u8, g: u8, b: u8, a: u8);
    fn glPolygonMode(face: GlEnum, mode: GlEnum);
    fn glBindBuffer(target: GlEnum, buf: u32);
    fn glDeleteBuffers(n: i32, buf: *const u32);
    fn glDrawElements(mode: GlEnum, count: i32, ty: GlEnum, indices: *const c_void);
    fn glGetError() -> GlEnum;
}

/// Имя cap → GLenum (`None` — неизвестное имя, вызов пропускается).
pub fn gl_cap_enum(name: &str) -> Option<GlEnum> {
    Some(match name {
        "GL_FOG" => 0x0B60,
        "GL_BLEND" => 0x0BE2,
        "GL_ALPHA_TEST" => 0x0BC0,
        "GL_TEXTURE_2D" => GL_TEXTURE_2D,
        "GL_DEPTH_TEST" => 0x0B71,
        "GL_CULL_FACE" => 0x0B44,
        "GL_DITHER" => 0x0BD0,
        "GL_SCISSOR_TEST" => 0x0C11,
        "GL_STENCIL_TEST" => 0x0B90,
        "GL_LIGHTING" => 0x0B50,
        "GL_COLOR_MATERIAL" => 0x0B57,
        "GL_TEXTURE_CUBE_MAP" => 0x8513,
        _ => return None,
    })
}

/// Имя blend-фактора → GLenum.
pub fn gl_blend_enum(name: &str) -> Option<GlEnum> {
    Some(match name {
        "GL_ZERO" => 0x0000,
        "GL_ONE" => 0x0001,
        "GL_SRC_COLOR" => 0x0300,
        "GL_ONE_MINUS_SRC_COLOR" => 0x0301,
        "GL_SRC_ALPHA" => 0x0302,
        "GL_ONE_MINUS_SRC_ALPHA" => 0x0303,
        "GL_DST_ALPHA" => 0x0304,
        "GL_ONE_MINUS_DST_ALPHA" => 0x0305,
        "GL_DST_COLOR" => 0x0306,
        "GL_ONE_MINUS_DST_COLOR" => 0x0307,
        "GL_SRC_ALPHA_SATURATE" => 0x0308,
        _ => return None,
    })
}

/// Имя tex-env режима → GLenum.
pub fn gl_tex_env_enum(name: &str) -> Option<GlEnum> {
    Some(match name {
        "GL_REPLACE" => 0x1E01,
        "GL_MODULATE" => 0x2100,
        "GL_DECAL" => 0x2101,
        "GL_BLEND" => 0x0BE2,
        "GL_ADD" => 0x0104,
        _ => return None,
    })
}

/// Имя depth-функции → GLenum.
pub fn gl_depth_func_enum(name: &str) -> Option<GlEnum> {
    Some(match name {
        "GL_NEVER" => 0x0200,
        "GL_LESS" => 0x0201,
        "GL_EQUAL" => 0x0202,
        "GL_LEQUAL" => 0x0203,
        "GL_GREATER" => 0x0204,
        "GL_NOTEQUAL" => 0x0205,
        "GL_GEQUAL" => 0x0206,
        "GL_ALWAYS" => 0x0207,
        _ => return None,
    })
}

/// Имя polygon-режима → GLenum.
pub fn gl_polygon_mode_enum(name: &str) -> Option<GlEnum> {
    Some(match name {
        "GL_POINT" => 0x1B00,
        "GL_LINE" => 0x1B01,
        "GL_FILL" => 0x1B02,
        _ => return None,
    })
}

/// Реальный GL-бэкенд поверх [`GlBackend`]: каждый метод — прямой вызов
/// соответствующего `gl*` в текущий контекст интегратора. Таблица типов/
/// имён текстур (`set_texture_type`/`free_texture`) ведётся локально,
/// как усечённый аналог `r_textures[]` из gl_image.c; мипмапы не генерятся
/// (фильтры LINEAR, clamp-to-edge) — полное соответствие
/// `GL_LoadTextureInternal` остаётся за интегратором.
#[derive(Debug)]
pub struct RealGl {
    /// Текстура-подстановка при `texnum <= 0` в `bind_texture`
    /// (в C это `tr.defaultTexture`); `0` — ничего не подставлять.
    pub default_texture: u32,
    texture_types: HashMap<i32, i32>,
    texture_names: HashMap<i32, String>,
    active_tmu: i32,
}
impl RealGl {
    pub fn new() -> Self {
        Self {
            default_texture: 0,
            texture_types: HashMap::new(),
            texture_names: HashMap::new(),
            active_tmu: 0,
        }
    }
    /// Бэкенд с заданной default-текстурой для `texnum <= 0`.
    pub fn with_default_texture(default_texture: u32) -> Self {
        Self {
            default_texture,
            ..Self::new()
        }
    }
    /// Тип текстуры из `set_texture_type` (`TEX_LIGHTMAP` и т.п.), если задан.
    pub fn texture_type(&self, texnum: i32) -> Option<i32> {
        self.texture_types.get(&texnum).copied()
    }
    /// Имя, с которым текстура загружалась через `load_texture_internal`.
    pub fn texture_name(&self, texnum: i32) -> Option<&str> {
        self.texture_names.get(&texnum).map(String::as_str)
    }
    /// Последний выбранный `select_texture` TMU.
    pub fn active_tmu(&self) -> i32 {
        self.active_tmu
    }
    /// `glGetError()` текущего контекста (0 = `GL_NO_ERROR`).
    pub fn get_error(&self) -> GlEnum {
        unsafe { glGetError() }
    }
}
impl Default for RealGl {
    fn default() -> Self {
        Self::new()
    }
}
impl GlBackend for RealGl {
    fn fog_color(&mut self, rgb: [f32; 3]) {
        // GL_FOG_COLOR читает 4 float'а; C передаёт vec4 — добиваем alpha=1.
        let c = [rgb[0], rgb[1], rgb[2], 1.0f32];
        unsafe { glFogfv(GL_FOG_COLOR, c.as_ptr()) }
    }
    fn bind_texture(&mut self, tmu: i32, texnum: i32) {
        if tmu >= 0 {
            self.select_texture(tmu);
        }
        let tex = if texnum > 0 {
            texnum as u32
        } else {
            self.default_texture
        };
        unsafe { glBindTexture(GL_TEXTURE_2D, tex) }
    }
    fn select_texture(&mut self, tmu: i32) {
        if tmu < 0 {
            return;
        }
        self.active_tmu = tmu;
        unsafe { glActiveTexture(GL_TEXTURE0 + tmu as GlEnum) }
    }
    fn tex_sub_image2d(&mut self, x: i32, y: i32, w: i32, h: i32, pixels: &[u8]) {
        if w <= 0 || h <= 0 || pixels.is_empty() {
            return;
        }
        unsafe {
            glTexSubImage2D(GL_TEXTURE_2D, 0, x, y, w, h, GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast())
        }
    }
    fn load_texture_internal(&mut self, name: &str, width: i32, height: i32, pixels: &[u8]) -> i32 {
        if width <= 0 || height <= 0 {
            return 0;
        }
        let mut tex: u32 = 0;
        unsafe { glGenTextures(1, &mut tex) };
        if tex == 0 {
            return 0;
        }
        let ptr = if pixels.is_empty() {
            std::ptr::null()
        } else {
            pixels.as_ptr().cast()
        };
        unsafe {
            glBindTexture(GL_TEXTURE_2D, tex);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
            glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA as i32, width, height, 0, GL_RGBA, GL_UNSIGNED_BYTE, ptr);
        }
        self.texture_names.insert(tex as i32, name.to_string());
        tex as i32
    }
    fn set_texture_type(&mut self, texnum: i32, ty: i32) {
        if texnum != 0 {
            self.texture_types.insert(texnum, ty);
        }
    }
    fn free_texture(&mut self, texnum: i32) {
        if texnum <= 0 {
            return;
        }
        let t = texnum as u32;
        unsafe { glDeleteTextures(1, &t) };
        self.texture_types.remove(&texnum);
        self.texture_names.remove(&texnum);
    }
    fn begin_polygon(&mut self) {
        unsafe { glBegin(GL_POLYGON) }
    }
    fn end_polygon(&mut self) {
        unsafe { glEnd() }
    }
    fn tex_coord2f(&mut self, s: f32, t: f32) {
        unsafe { glTexCoord2f(s, t) }
    }
    fn vertex3fv(&mut self, v: [f32; 3]) {
        unsafe { glVertex3fv(v.as_ptr()) }
    }
    fn enable(&mut self, cap: &str) {
        if let Some(c) = gl_cap_enum(cap) {
            unsafe { glEnable(c) }
        }
    }
    fn disable(&mut self, cap: &str) {
        if let Some(c) = gl_cap_enum(cap) {
            unsafe { glDisable(c) }
        }
    }
    fn blend_func(&mut self, src: &str, dst: &str) {
        if let (Some(s), Some(d)) = (gl_blend_enum(src), gl_blend_enum(dst)) {
            unsafe { glBlendFunc(s, d) }
        }
    }
    fn tex_env_mode(&mut self, mode: &str) {
        if let Some(m) = gl_tex_env_enum(mode) {
            unsafe { glTexEnvf(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, m as f32) }
        }
    }
    fn depth_mask(&mut self, on: bool) {
        unsafe { glDepthMask(on as u8) }
    }
    fn depth_func(&mut self, func: &str) {
        if let Some(f) = gl_depth_func_enum(func) {
            unsafe { glDepthFunc(f) }
        }
    }
    fn color4f(&mut self, r: f32, g: f32, b: f32, a: f32) {
        unsafe { glColor4f(r, g, b, a) }
    }
    fn color4ub(&mut self, r: u8, g: u8, b: u8, a: u8) {
        unsafe { glColor4ub(r, g, b, a) }
    }
    fn polygon_mode(&mut self, mode: &str) {
        if let Some(m) = gl_polygon_mode_enum(mode) {
            unsafe { glPolygonMode(GL_FRONT_AND_BACK, m) }
        }
    }
    fn bind_buffer(&mut self, glindex: u32) {
        unsafe { glBindBuffer(GL_ARRAY_BUFFER, glindex) }
    }
    fn delete_buffer(&mut self, glindex: u32) {
        if glindex != 0 {
            unsafe { glDeleteBuffers(1, &glindex) }
        }
    }
    fn draw_elements(&mut self, indices: &[u16]) {
        if indices.is_empty() {
            return;
        }
        unsafe {
            glDrawElements(GL_TRIANGLES, indices.len() as i32, GL_UNSIGNED_SHORT, indices.as_ptr().cast())
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GlCall {
    FogColor([f32; 3]),
    BindTexture(i32, i32),
    SelectTexture(i32),
    TexSubImage2d { x: i32, y: i32, w: i32, h: i32, len: usize },
    LoadTextureInternal { name: String, w: i32, h: i32, len: usize },
    SetTextureType(i32, i32),
    FreeTexture(i32),
    BeginPolygon,
    EndPolygon,
    TexCoord2f(f32, f32),
    Vertex3fv([f32; 3]),
    Enable(String),
    Disable(String),
    BlendFunc(String, String),
    TexEnvMode(String),
    DepthMask(bool),
    DepthFunc(String),
    Color4f(f32, f32, f32, f32),
    Color4ub(u8, u8, u8, u8),
    PolygonMode(String),
    BindBuffer(u32),
    DeleteBuffer(u32),
    DrawElements(Vec<u16>),
}

/// Записывающий бэкенд: данные вызовов проверяются тестами.
#[derive(Debug, Default)]
pub struct RecordingGl {
    pub calls: Vec<GlCall>,
    next_texnum: i32,
}
impl RecordingGl {
    pub fn new() -> Self {
        Self {
            calls: Vec::new(),
            next_texnum: 1000,
        }
    }
    pub fn count_matching(&self, pred: impl Fn(&GlCall) -> bool) -> usize {
        self.calls.iter().filter(|c| pred(c)).count()
    }
}
impl GlBackend for RecordingGl {
    fn fog_color(&mut self, rgb: [f32; 3]) { self.calls.push(GlCall::FogColor(rgb)); }
    fn bind_texture(&mut self, tmu: i32, texnum: i32) { self.calls.push(GlCall::BindTexture(tmu, texnum)); }
    fn select_texture(&mut self, tmu: i32) { self.calls.push(GlCall::SelectTexture(tmu)); }
    fn tex_sub_image2d(&mut self, x: i32, y: i32, w: i32, h: i32, pixels: &[u8]) {
        self.calls.push(GlCall::TexSubImage2d { x, y, w, h, len: pixels.len() });
    }
    fn load_texture_internal(&mut self, name: &str, width: i32, height: i32, pixels: &[u8]) -> i32 {
        self.calls.push(GlCall::LoadTextureInternal {
            name: name.to_string(),
            w: width,
            h: height,
            len: pixels.len(),
        });
        let t = self.next_texnum;
        self.next_texnum += 1;
        t
    }
    fn set_texture_type(&mut self, texnum: i32, ty: i32) { self.calls.push(GlCall::SetTextureType(texnum, ty)); }
    fn free_texture(&mut self, texnum: i32) { self.calls.push(GlCall::FreeTexture(texnum)); }
    fn begin_polygon(&mut self) { self.calls.push(GlCall::BeginPolygon); }
    fn end_polygon(&mut self) { self.calls.push(GlCall::EndPolygon); }
    fn tex_coord2f(&mut self, s: f32, t: f32) { self.calls.push(GlCall::TexCoord2f(s, t)); }
    fn vertex3fv(&mut self, v: [f32; 3]) { self.calls.push(GlCall::Vertex3fv(v)); }
    fn enable(&mut self, cap: &str) { self.calls.push(GlCall::Enable(cap.to_string())); }
    fn disable(&mut self, cap: &str) { self.calls.push(GlCall::Disable(cap.to_string())); }
    fn blend_func(&mut self, src: &str, dst: &str) { self.calls.push(GlCall::BlendFunc(src.to_string(), dst.to_string())); }
    fn tex_env_mode(&mut self, mode: &str) { self.calls.push(GlCall::TexEnvMode(mode.to_string())); }
    fn depth_mask(&mut self, on: bool) { self.calls.push(GlCall::DepthMask(on)); }
    fn depth_func(&mut self, func: &str) { self.calls.push(GlCall::DepthFunc(func.to_string())); }
    fn color4f(&mut self, r: f32, g: f32, b: f32, a: f32) { self.calls.push(GlCall::Color4f(r, g, b, a)); }
    fn color4ub(&mut self, r: u8, g: u8, b: u8, a: u8) { self.calls.push(GlCall::Color4ub(r, g, b, a)); }
    fn polygon_mode(&mut self, mode: &str) { self.calls.push(GlCall::PolygonMode(mode.to_string())); }
    fn bind_buffer(&mut self, id: u32) { self.calls.push(GlCall::BindBuffer(id)); }
    fn delete_buffer(&mut self, id: u32) { self.calls.push(GlCall::DeleteBuffer(id)); }
    fn draw_elements(&mut self, indices: &[u16]) { self.calls.push(GlCall::DrawElements(indices.to_vec())); }
}

/// Чужие подсистемы gl_rsurf.c (gl_cull/gl_warp/gl_decals/gl_mirror/gl_rlight/
/// gl_refrag). Дефолты безвредны; боевой путь обязан переопределить.
pub trait SurfaceHooks {
    fn cull_surface(&mut self, _surf_idx: usize, _surf: &Surface, _clipflags: u32) -> bool { false }
    fn emit_water_polys(&mut self, _polys: &[GlPoly], _nocull: bool) {}
    fn emit_sky_layers(&mut self, _surf_idx: usize, _surf: &Surface) {}
    fn draw_surface_decals(&mut self, _surf_idx: usize, _surf: &Surface) {}
    fn store_efrags(&mut self, _leaf_idx: usize) {}
    fn mark_lights(&mut self, _light_idx: usize, _bit: u32) {}
    fn begin_draw_mirror(&mut self, _surf: &Surface) {}
    fn end_draw_mirror(&mut self) {}
    fn decal_setup_verts(&mut self, _surf_idx: usize, _surf: &Surface) -> Vec<PolyVert> { Vec::new() }
    fn draw_sky_chain(&mut self, _surfaces: &[usize]) {}
    fn add_sky_box_surface(&mut self, _surf_idx: usize) {}
}

/// Пустой/записывающий хук для тестов и PASS 1.
#[derive(Debug, Default)]
pub struct NullHooks {
    pub cull_everything: bool,
    pub cull_calls: usize,
    pub water_calls: usize,
    pub sky_layer_calls: usize,
    pub decal_calls: usize,
    pub efrag_calls: usize,
    pub marked_lights: Vec<usize>,
}
impl SurfaceHooks for NullHooks {
    fn cull_surface(&mut self, _i: usize, _s: &Surface, _f: u32) -> bool {
        self.cull_calls += 1;
        self.cull_everything
    }
    fn emit_water_polys(&mut self, _p: &[GlPoly], _n: bool) { self.water_calls += 1; }
    fn emit_sky_layers(&mut self, _i: usize, _s: &Surface) { self.sky_layer_calls += 1; }
    fn draw_surface_decals(&mut self, _i: usize, _s: &Surface) { self.decal_calls += 1; }
    fn store_efrags(&mut self, _i: usize) { self.efrag_calls += 1; }
    fn mark_lights(&mut self, idx: usize, _b: u32) { self.marked_lights.push(idx); }
}

// ============================ LM_UploadBlock / LM_UploadDynamicBlock ============================

#[derive(Debug)]
pub struct LightmapTextures {
    pub textures: [i32; MAX_LIGHTMAPS],
    pub deluxe: [i32; MAX_LIGHTMAPS],
    pub mirrors: [i32; MAX_MIRRORS],
}

// Ручной Default: std реализует Default для массивов только до 32 элементов,
// а MAX_LIGHTMAPS=256.
impl Default for LightmapTextures {
    fn default() -> Self {
        Self {
            textures: [0; MAX_LIGHTMAPS],
            deluxe: [0; MAX_LIGHTMAPS],
            mirrors: [0; MAX_MIRRORS],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UploadEnv {
    pub block_size: i32,
    pub large_lightmaps: bool,
    pub dlight_texture: i32,
    pub dlight_texture2: i32,
    pub is_q1_bsp: bool,
    pub has_deluxemap: bool,
}
impl Default for UploadEnv {
    fn default() -> Self {
        Self {
            block_size: BLOCK_SIZE_DEFAULT,
            large_lightmaps: false,
            dlight_texture: 0,
            dlight_texture2: 0,
            is_q1_bsp: false,
            has_deluxemap: false,
        }
    }
}

/// `LM_UploadDynamicBlock`: только TexSubImage2D на занятую высоту (bind — у вызывающего).
pub fn lm_upload_dynamic_block<G: GlBackend>(gl: &mut G, st: &LightmapState, env: &UploadEnv) -> i32 {
    let bs = env.block_size.clamp(1, BLOCK_SIZE_MAX);
    let height = st.block_height(bs);
    let len = (bs * height * 4).max(0) as usize;
    let len = len.min(st.lightmap_buffer.len());
    gl.tex_sub_image2d(0, 0, bs, height, &st.lightmap_buffer[..len]);
    height
}

/// `LM_UploadBlock(dynamic)`. Статическая ветка после загрузки при
/// `current==MAX_LIGHTMAPS` возвращает `Err(AllocBlockFull)` (в C Host_Error).
pub fn lm_upload_block<G: GlBackend>(
    gl: &mut G,
    st: &mut LightmapState,
    texs: &mut LightmapTextures,
    dynamic: bool,
    env: &UploadEnv,
) -> RsurfResult<i32> {
    let bs = env.block_size.clamp(1, BLOCK_SIZE_MAX);
    if dynamic {
        let tex = if env.large_lightmaps {
            env.dlight_texture2
        } else {
            env.dlight_texture
        };
        gl.bind_texture(XASH_TEXTURE0, tex);
        lm_upload_dynamic_block(gl, st, env);
        return Ok(tex);
    }
    let i = st.current_lightmap_texture;
    if i >= MAX_LIGHTMAPS {
        return Err(RsurfError::AllocBlockFull);
    }
    let full_len = (bs * bs * 4).max(0) as usize;
    let buf_len = full_len.min(st.lightmap_buffer.len());
    let name = format!("*lightmap{i}");
    let tex = gl.load_texture_internal(&name, bs, bs, &st.lightmap_buffer[..buf_len]);
    gl.set_texture_type(tex, TEX_LIGHTMAP);
    texs.textures[i] = tex;
    if env.has_deluxemap {
        let dname = format!("*deluxemap{i}");
        let dlen = full_len.min(st.deluxemap_buffer.len());
        texs.deluxe[i] = gl.load_texture_internal(&dname, bs, bs, &st.deluxemap_buffer[..dlen]);
    }
    st.current_lightmap_texture += 1;
    if st.current_lightmap_texture == MAX_LIGHTMAPS {
        return Err(RsurfError::AllocBlockFull);
    }
    Ok(tex)
}

/// Циклы освобождения `for(i...){ if(!tex) break; GL_FreeTexture }`.
pub fn free_textures_until_zero<G: GlBackend>(gl: &mut G, arr: &[i32]) {
    for &t in arr {
        if t == 0 {
            break;
        }
        gl.free_texture(t);
    }
}

// ============================ R_BuildLightMap / R_BuildDeluxeMap / R_AddDynamicLights ============================

#[derive(Debug, Clone)]
pub struct LightmapBuildEnv<'a> {
    pub lm_sample_size: i32,
    pub lightstylevalue: &'a [i32],
    pub tex_gamma: &'a [u8; 256],
}
impl<'a> LightmapBuildEnv<'a> {
    pub fn style_value(&self, style: u8) -> i32 {
        self.lightstylevalue.get(style as usize).copied().unwrap_or(0)
    }
}

#[derive(Debug, Clone)]
pub struct DynLightCall<'a> {
    pub lights: &'a [DLight],
    pub local_origins: &'a [Vec3], // уже в локальном пространстве модели (Matrix4x4_VectorITransform — у вызывающего)
}

/// Суммирование стилей в `r_blocklights` (`R_BuildLightMap`, без динамического света).
pub fn build_lightmap_blocklights(
    surf: &Surface,
    samples: &[Color24],
    env: &LightmapBuildEnv,
) -> Vec<[u32; 3]> {
    let (smax, tmax) = surface_sample_counts(surf, env.lm_sample_size);
    let size = (smax.max(0) * tmax.max(0)) as usize;
    let mut bl = vec![[0u32; 3]; size];
    let mut cursor = 0usize;
    for map in 0..MAXLIGHTMAPS {
        let style = surf.styles[map];
        if style == LS_NONE || cursor >= samples.len() {
            break;
        }
        let scale = env.style_value(style).max(0) as u32;
        for cell in bl.iter_mut() {
            if cursor >= samples.len() {
                break;
            }
            let lm = samples[cursor];
            cursor += 1;
            cell[0] += texture_to_tex_gamma(env.tex_gamma, lm.r) * scale;
            cell[1] += texture_to_tex_gamma(env.tex_gamma, lm.g) * scale;
            cell[2] += texture_to_tex_gamma(env.tex_gamma, lm.b) * scale;
        }
        if cursor >= samples.len() && size > 0 {
            // C остановился бы на `lm`-проверке в начале следующего map
            if map + 1 < MAXLIGHTMAPS && surf.styles[map + 1] != LS_NONE {
                // не хватает данных — как C с NULL lm на следующем стиле
                // (но только если курсор реально исчерпан)
                break;
            }
        }
    }
    bl
}

/// `R_AddDynamicLights`: добавление dlight в `r_blocklights` на месте.
pub fn add_dynamic_lights(
    blocklights: &mut [[u32; 3]],
    surf: &Surface,
    lm_sample_size: i32,
    call: &DynLightCall,
    tex_gamma: &[u8; 256],
) {
    let (smax, tmax) = surface_sample_counts(surf, lm_sample_size);
    if smax <= 0 || tmax <= 0 {
        return;
    }
    let tex = &surf.texinfo;
    let n = call.lights.len().min(call.local_origins.len()).min(MAX_DLIGHTS);
    for lnum in 0..n {
        if surf.dlightbits & (1u32 << lnum) == 0 {
            continue;
        }
        let dl = &call.lights[lnum];
        let origin_l = call.local_origins[lnum];
        let mut rad = dl.radius;
        let dist = plane_diff(&origin_l, &surf.plane);
        rad -= dist.abs();
        let mut minlight = dl.minlight;
        if rad < minlight {
            continue;
        }
        minlight = rad - minlight;
        let impact: Vec3 = if surf.plane.ty < 3 {
            let mut v = origin_l;
            v[surf.plane.ty as usize] -= dist;
            v
        } else {
            [
                origin_l[0] - dist * surf.plane.normal[0],
                origin_l[1] - dist * surf.plane.normal[1],
                origin_l[2] - dist * surf.plane.normal[2],
            ]
        };
        let sl = dot3(&impact, &[tex.vecs[0][0], tex.vecs[0][1], tex.vecs[0][2]]) + tex.vecs[0][3]
            - surf.texturemins[0] as f32;
        let tl = dot3(&impact, &[tex.vecs[1][0], tex.vecs[1][1], tex.vecs[1][2]]) + tex.vecs[1][3]
            - surf.texturemins[1] as f32;
        let lm = lm_sample_size as f32;
        for t in 0..tmax {
            let td = ((tl - t as f32 * lm) as i32).abs();
            for s in 0..smax {
                let sd = ((sl - s as f32 * lm) as i32).abs();
                let d = if sd > td { sd + (td >> 1) } else { td + (sd >> 1) };
                if (d as f32) < minlight {
                    let idx = (t * smax + s) as usize;
                    if idx >= blocklights.len() {
                        continue;
                    }
                    let gain = rad - d as f32;
                    for c in 0..3 {
                        let col = match c {
                            0 => dl.color.r,
                            1 => dl.color.g,
                            _ => dl.color.b,
                        };
                        // C: uint += float (конверсия результата каждый раз)
                        let v = blocklights[idx][c] as f32
                            + gain * texture_to_tex_gamma(tex_gamma, col) as f32;
                        blocklights[idx][c] = if v <= 0.0 { 0 } else { v as u32 };
                    }
                }
            }
        }
    }
}

/// Полный `R_BuildLightMap`: стили (+динамика по условию вызывающего) -> байты.
pub fn build_lightmap_into(
    surf: &Surface,
    samples: &[Color24],
    env: &LightmapBuildEnv,
    dest: &mut [u8],
    stride: usize,
    dynamic: Option<&DynLightCall>,
) -> RsurfResult<()> {
    let (smax, tmax) = surface_sample_counts(surf, env.lm_sample_size);
    let mut bl = build_lightmap_blocklights(surf, samples, env);
    if let Some(call) = dynamic {
        add_dynamic_lights(&mut bl, surf, env.lm_sample_size, call, env.tex_gamma);
    }
    let row_bytes = (smax.max(0) as usize) * 4;
    if stride < row_bytes {
        return Err(RsurfError::DestTooSmall);
    }
    let mut src = 0usize;
    let mut offset = 0usize;
    for _t in 0..tmax.max(0) {
        for _s in 0..smax.max(0) {
            if offset + 4 > dest.len() || src >= bl.len() {
                return Err(RsurfError::DestTooSmall);
            }
            dest[offset] = ((bl[src][0] >> 7).min(255)) as u8;
            dest[offset + 1] = ((bl[src][1] >> 7).min(255)) as u8;
            dest[offset + 2] = ((bl[src][2] >> 7).min(255)) as u8;
            dest[offset + 3] = 255;
            src += 1;
            offset += 4;
        }
        offset += stride - row_bytes;
    }
    Ok(())
}

/// Суммирование `R_BuildDeluxeMap` в signed-буфер: `(dm-128) * (|lm|*scale)`.
pub fn build_deluxe_blocklights(
    surf: &Surface,
    samples: &[Color24],
    deluxe: &[Color24],
    env: &LightmapBuildEnv,
) -> Vec<[i32; 3]> {
    let (smax, tmax) = surface_sample_counts(surf, env.lm_sample_size);
    let size = (smax.max(0) * tmax.max(0)) as usize;
    let mut bl = vec![[0i32; 3]; size];
    let mut cursor = 0usize;
    for map in 0..MAXLIGHTMAPS {
        let style = surf.styles[map];
        if style == LS_NONE || cursor >= samples.len() || cursor >= deluxe.len() {
            break;
        }
        let scale = env.style_value(style) as f32;
        for cell in bl.iter_mut() {
            if cursor >= samples.len() || cursor >= deluxe.len() {
                break;
            }
            let lm = samples[cursor];
            let dm = deluxe[cursor];
            cursor += 1;
            let v: Vec3 = [lm.r as f32, lm.g as f32, lm.b as f32];
            let l = (vec_length(&v) * scale) as i32;
            cell[0] += (dm.r as i32 - 128) * l;
            cell[1] += (dm.g as i32 - 128) * l;
            cell[2] += (dm.b as i32 - 128) * l;
        }
    }
    bl
}

/// Полный `R_BuildDeluxeMap`: signed-буфер -> нормализованные байты (`n*128+128`).
pub fn build_deluxe_into(
    surf: &Surface,
    samples: &[Color24],
    deluxe: &[Color24],
    env: &LightmapBuildEnv,
    dest: &mut [u8],
    stride: usize,
) -> RsurfResult<()> {
    let (smax, tmax) = surface_sample_counts(surf, env.lm_sample_size);
    let bl = build_deluxe_blocklights(surf, samples, deluxe, env);
    let row_bytes = (smax.max(0) as usize) * 4;
    if stride < row_bytes {
        return Err(RsurfError::DestTooSmall);
    }
    let mut src = 0usize;
    let mut offset = 0usize;
    for _t in 0..tmax.max(0) {
        for _s in 0..smax.max(0) {
            if offset + 4 > dest.len() || src >= bl.len() {
                return Err(RsurfError::DestTooSmall);
            }
            let mut n: Vec3 = [bl[src][0] as f32, bl[src][1] as f32, bl[src][2] as f32];
            normalize3(&mut n);
            for c in 0..3 {
                let l = (n[c] * 128.0 + 128.0) as i32;
                dest[offset + c] = bound_i(0, l, 255) as u8;
            }
            dest[offset + 3] = 255;
            src += 1;
            offset += 4;
        }
        offset += stride - row_bytes;
    }
    Ok(())
}

/// `R_SetCacheState`: закэшировать текущие значения световых стилей поверхности.
pub fn set_cache_state(surf: &mut Surface, lightstylevalue: &[i32]) {
    for map in 0..MAXLIGHTMAPS {
        let style = surf.styles[map];
        if style == LS_NONE {
            break;
        }
        surf.cached_light[map] = lightstylevalue.get(style as usize).copied().unwrap_or(0);
    }
}

/// Первый изменённый стиль (цикл проверки в R_RenderBrushPoly/R_CheckLightMap).
pub fn first_changed_style(surf: &Surface, lightstylevalue: &[i32]) -> Option<usize> {
    for map in 0..MAXLIGHTMAPS {
        let style = surf.styles[map];
        if style == LS_NONE {
            return None;
        }
        let cur = lightstylevalue.get(style as usize).copied().unwrap_or(0);
        if cur != surf.cached_light[map] {
            return Some(map);
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightmapKind {
    UpToDate,
    DynamicChain,
    RebuildInPlace,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightmapCheck {
    pub kind: LightmapKind,
    pub maps_scanned: usize,
}

/// `R_CheckLightMap` (решение без GL-загрузки): up-to-date / dynamic chain /
/// перестроить in-place (стиль >=32 или 0 и не текущий кадр dlight).
pub fn check_lightmap(surf: &Surface, framecount: i32, lightstylevalue: &[i32]) -> LightmapCheck {
    let mut maps = 0usize;
    let mut is_dynamic = false;
    while maps < MAXLIGHTMAPS && surf.styles[maps] != LS_NONE {
        let cur = lightstylevalue.get(surf.styles[maps] as usize).copied().unwrap_or(0);
        if cur != surf.cached_light[maps] {
            is_dynamic = true;
            break;
        }
        maps += 1;
    }
    if !is_dynamic && (surf.dlightframe != framecount || maps == MAXLIGHTMAPS) {
        return LightmapCheck {
            kind: LightmapKind::UpToDate,
            maps_scanned: maps,
        };
    }
    // В C при maps==MAXLIGHTMAPS здесь чтение styles[4] (UB); порт страхует.
    if maps < MAXLIGHTMAPS
        && (surf.styles[maps] >= 32 || surf.styles[maps] == 0)
        && surf.dlightframe != framecount
    {
        LightmapCheck {
            kind: LightmapKind::RebuildInPlace,
            maps_scanned: maps,
        }
    } else {
        LightmapCheck {
            kind: LightmapKind::DynamicChain,
            maps_scanned: maps,
        }
    }
}

// ============================ fog (GL_SetupFogColorForSurfaces / GL_ResetFogColor) ============================

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FogEnv {
    pub fog_enabled: bool,
    pub fog_custom: bool,
    pub only_client_draw: bool,
    pub has_current_entity: bool,
    pub rendermode_trans_texture: bool,
    pub fog_color: [f32; 3],
    pub detail_textures: bool,
}
impl Default for FogEnv {
    fn default() -> Self {
        Self {
            fog_enabled: false,
            fog_custom: false,
            only_client_draw: false,
            has_current_entity: true,
            rendermode_trans_texture: false,
            fog_color: [0.0; 3],
            detail_textures: false,
        }
    }
}

/// Чистый расчёт `GL_SetupFogColorForSurfaces`: `None` — ранний return в C
/// (GL не вызывается), `Some(raw)` — TransTexture, иначе pow-коррекция.
pub fn surface_fog_color(env: &FogEnv) -> Option<[f32; 3]> {
    if (!env.fog_enabled && !env.fog_custom) || env.only_client_draw || !env.has_current_entity {
        return None;
    }
    if env.rendermode_trans_texture {
        return Some(env.fog_color);
    }
    let (div, factor) = if env.detail_textures { (2.0, 3.0) } else { (1.0, 2.0) };
    let mut out = [0.0f32; 3];
    for i in 0..3 {
        out[i] = (env.fog_color[i] / div).powf(1.0 / factor);
    }
    Some(out)
}
pub fn gl_setup_fog_color_for_surfaces<G: GlBackend>(gl: &mut G, env: &FogEnv) -> bool {
    match surface_fog_color(env) {
        Some(c) => {
            gl.fog_color(c);
            true
        }
        None => false,
    }
}
/// `GL_ResetFogColor`: восстановить исходный fog-цвет, если туман включён.
pub fn gl_reset_fog_color<G: GlBackend>(gl: &mut G, env: &FogEnv) -> bool {
    if (env.fog_enabled || env.fog_custom) && !env.only_client_draw {
        gl.fog_color(env.fog_color);
        true
    } else {
        false
    }
}

// ============================ DrawGLPoly / DrawGLPolyChain ============================

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConveyorCtx {
    pub rendercolor: [u8; 3], // r,g,b текущей сущности
    pub time: f32,
    pub src_width: f32,
}

/// Скролл конвейера из `DrawGLPoly`: скорость из rendercolor.g/b, знак — r.
pub fn conveyor_offsets(ctx: &ConveyorCtx) -> (f32, f32) {
    if ctx.src_width == 0.0 {
        return (0.0, 0.0);
    }
    let mut speed = (((ctx.rendercolor[1] as u32) << 8) | ctx.rendercolor[2] as u32) as f32 / 16.0;
    if ctx.rendercolor[0] != 0 {
        speed = -speed;
    }
    let rate = speed.abs() / ctx.src_width;
    let angle_rad = if speed >= 0.0 { 180.0 } else { 0.0 } * (core::f32::consts::PI / 180.0);
    let (sy, cy) = angle_rad.sin_cos();
    let mut so = ctx.time * cy * rate;
    let mut to = ctx.time * sy * rate;
    if so < 0.0 {
        so += 1.0 + (-(so as i32)) as f32;
    }
    if to < 0.0 {
        to += 1.0 + (-(to as i32)) as f32;
    }
    so -= (so as i32) as f32;
    to -= (to as i32) as f32;
    (so, to)
}

/// `DrawGLPoly` через [`GlBackend`]. Возвращает число выведенных вершин.
pub fn draw_gl_poly<G: GlBackend>(
    gl: &mut G,
    poly: &GlPoly,
    x_scale: f32,
    y_scale: f32,
    conveyor: Option<&ConveyorCtx>,
    fog: Option<&FogEnv>,
) -> usize {
    let tiled = poly.flags & SURF_DRAWTILED != 0;
    if tiled {
        if let Some(f) = fog {
            gl_reset_fog_color(gl, f);
        }
    }
    let (so, to) = match conveyor {
        Some(c) if poly.flags & SURF_CONVEYOR != 0 => conveyor_offsets(c),
        _ => (0.0, 0.0),
    };
    let has_scale = x_scale != 0.0 && y_scale != 0.0;
    gl.begin_polygon();
    for v in &poly.verts {
        if has_scale {
            gl.tex_coord2f((v[3] + so) * x_scale, (v[4] + to) * y_scale);
        } else {
            gl.tex_coord2f(v[3] + so, v[4] + to);
        }
        gl.vertex3fv([v[0], v[1], v[2]]);
    }
    gl.end_polygon();
    if tiled {
        if let Some(f) = fog {
            gl_setup_fog_color_for_surfaces(gl, f);
        }
    }
    poly.verts.len()
}

/// `DrawGLPolyChain`: проход по цепочке полигонов (здесь — срез в порядке chain).
pub fn draw_gl_poly_chain<G: GlBackend>(gl: &mut G, polys: &[GlPoly], soffset: f32, toffset: f32) -> usize {
    let dynamic = !(soffset == 0.0 && toffset == 0.0);
    let mut n = 0usize;
    for p in polys {
        gl.begin_polygon();
        for v in &p.verts {
            if dynamic {
                gl.tex_coord2f(v[5] - soffset, v[6] - toffset);
            } else {
                gl.tex_coord2f(v[5], v[6]);
            }
            gl.vertex3fv([v[0], v[1], v[2]]);
            n += 1;
        }
        gl.end_polygon();
    }
    n
}

// ============================ R_HasLightmap / R_SurfaceCompare ============================

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HasLightmapEnv {
    pub fullbright_cvar: bool,
    pub has_lightdata: bool,
    pub rendermode: Option<i32>,
    pub effects: u32,
}
impl Default for HasLightmapEnv {
    fn default() -> Self {
        Self {
            fullbright_cvar: false,
            has_lightdata: true,
            rendermode: None,
            effects: 0,
        }
    }
}

/// `R_HasLightmap`.
pub fn r_has_lightmap(env: &HasLightmapEnv) -> bool {
    if env.fullbright_cvar || !env.has_lightdata {
        return false;
    }
    if let Some(mode) = env.rendermode {
        match mode {
            K_RENDER_TRANS_TEXTURE | K_RENDER_TRANS_COLOR | K_RENDER_TRANS_ADD | K_RENDER_GLOW => {
                return false;
            }
            _ => {}
        }
        if env.effects & EF_FULLBRIGHT != 0 {
            return false;
        }
    }
    true
}

/// Длина сравнения из `R_SurfaceCompare`: `dot(ent_origin+surf_origin, vforward) - viewplanedist`.
pub fn surface_plane_len(
    entity_origin: &Vec3,
    surf_origin: &Vec3,
    vforward: &Vec3,
    viewplanedist: f32,
) -> f32 {
    let org = add3(entity_origin, surf_origin);
    dot3(&org, vforward) - viewplanedist
}

/// `R_SurfaceCompare` как Ordering: больший len раньше (возврат -1 в C).
pub fn surface_compare(len1: f32, len2: f32) -> core::cmp::Ordering {
    if len1 > len2 {
        core::cmp::Ordering::Less
    } else if len1 < len2 {
        core::cmp::Ordering::Greater
    } else {
        core::cmp::Ordering::Equal
    }
}

/// Сортировка translucent-поверхностей от дальних к ближним (qsort в C).
pub fn sort_surfaces_far_to_near(ids: &mut [usize], len_of: impl Fn(usize) -> f32) {
    ids.sort_by(|&a, &b| surface_compare(len_of(a), len_of(b)));
}

// ============================ цепочки поверхностей (texturechain/lightmapchain/skychain) ============================

/// Ссылка на поверхность в цепочке: `(модель, поверхность)` вместо указателя `msurface_t*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChainRef {
    pub model: usize,
    pub surf: usize,
}
impl ChainRef {
    pub fn new(model: usize, surf: usize) -> Self {
        Self { model, surf }
    }
}

/// Головы цепочек gl_rsurf.c: `texture->texturechain`, `gl_lms.lightmap_surfaces[]`,
/// `gl_lms.dynamic_surfaces`, `skychain`. Список хранится в порядке обхода
/// (голова первой); push — prepend в C.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SurfaceChains {
    pub texture_heads: Vec<Vec<ChainRef>>,
    pub lightmap_heads: Vec<Vec<ChainRef>>,
    pub dynamic: Vec<ChainRef>,
    pub sky: Vec<ChainRef>,
}
impl SurfaceChains {
    pub fn new(num_textures: usize, num_lightmaps: usize) -> Self {
        Self {
            texture_heads: vec![Vec::new(); num_textures],
            lightmap_heads: vec![Vec::new(); num_lightmaps],
            dynamic: Vec::new(),
            sky: Vec::new(),
        }
    }
    fn ensure_texture(&mut self, tex: usize) {
        if tex >= self.texture_heads.len() {
            self.texture_heads.resize(tex + 1, Vec::new());
        }
    }
    fn ensure_lightmap(&mut self, lm: usize) {
        if lm >= self.lightmap_heads.len() {
            self.lightmap_heads.resize(lm + 1, Vec::new());
        }
    }
    pub fn push_texture(&mut self, tex: usize, r: ChainRef) {
        self.ensure_texture(tex);
        self.texture_heads[tex].push(r);
    }
    pub fn push_lightmap(&mut self, lm: usize, r: ChainRef) {
        self.ensure_lightmap(lm);
        self.lightmap_heads[lm].push(r);
    }
    pub fn push_dynamic(&mut self, r: ChainRef) {
        self.dynamic.push(r);
    }
    pub fn push_sky(&mut self, r: ChainRef) {
        self.sky.push(r);
    }
    pub fn walk_texture(&self, tex: usize) -> Vec<ChainRef> {
        self.texture_heads.get(tex).map(|v| v.iter().rev().copied().collect()).unwrap_or_default()
    }
    pub fn walk_lightmap(&self, lm: usize) -> Vec<ChainRef> {
        self.lightmap_heads.get(lm).map(|v| v.iter().rev().copied().collect()).unwrap_or_default()
    }
    pub fn walk_dynamic(&self) -> Vec<ChainRef> {
        self.dynamic.iter().rev().copied().collect()
    }
    pub fn walk_sky(&self) -> Vec<ChainRef> {
        self.sky.iter().rev().copied().collect()
    }
    /// Забрать цепочку текстуры и очистить голову (`t->texturechain = NULL`).
    pub fn take_texture(&mut self, tex: usize) -> Vec<ChainRef> {
        match self.texture_heads.get_mut(tex) {
            Some(v) => core::mem::take(v),
            None => Vec::new(),
        }
    }
    pub fn clear_lightmaps(&mut self) {
        for h in self.lightmap_heads.iter_mut() {
            h.clear();
        }
        self.dynamic.clear();
    }
    pub fn clear_sky(&mut self) {
        self.sky.clear();
    }
    pub fn clear_all(&mut self) {
        for h in self.texture_heads.iter_mut() {
            h.clear();
        }
        self.clear_lightmaps();
        self.clear_sky();
    }
    pub fn is_empty(&self) -> bool {
        self.texture_heads.iter().all(|v| v.is_empty())
            && self.lightmap_heads.iter().all(|v| v.is_empty())
            && self.dynamic.is_empty()
            && self.sky.is_empty()
    }
    pub fn total(&self) -> usize {
        self.texture_heads.iter().map(|v| v.len()).sum::<usize>()
            + self.lightmap_heads.iter().map(|v| v.len()).sum::<usize>()
            + self.dynamic.len()
            + self.sky.len()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChainPlanAction {
    RenderAll,
    RenderWater,
    /// Непрозрачная вода уже отрисована в обычном проходе (chain не чистится).
    SkipTranslucentWater,
    /// Текстура неба при включённой sky sphere.
    SkySphereDrawn,
    /// Текстура неба БЕЗ sky sphere: DrawSkyChain не вызывается, chain чистится.
    SkySkipped,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextureChainPlan {
    pub tex_idx: usize,
    pub surfaces: Vec<ChainRef>,
    pub action: ChainPlanAction,
    pub clears_chain: bool,
}

fn first_surface_flags(model: &Model, chain: &[ChainRef]) -> u32 {
    match chain.first() {
        Some(r) if r.model == 0 => model
            .surfaces
            .get(r.surf)
            .map(|s| s.flags)
            .unwrap_or(0),
        _ => 0,
    }
}

/// Планирование `R_DrawTextureChains` (мировая модель, chain refs с model==0
/// для проверки флагов первой поверхности; чужие модели — без turb-проверки).
pub fn plan_texture_chains(
    model: &Model,
    chains: &SurfaceChains,
    skytexturenum: i32,
    sky_sphere: bool,
    wateralpha: f32,
) -> Vec<TextureChainPlan> {
    let mut out = Vec::new();
    for i in 0..model.textures.len() {
        if model.textures[i].is_none() {
            continue;
        }
        let surfaces = chains.walk_texture(i);
        if surfaces.is_empty() {
            continue;
        }
        if i as i32 == skytexturenum {
            out.push(TextureChainPlan {
                tex_idx: i,
                surfaces,
                action: if sky_sphere {
                    ChainPlanAction::SkySphereDrawn
                } else {
                    ChainPlanAction::SkySkipped
                },
                clears_chain: true,
            });
            continue;
        }
        let first_flags = first_surface_flags(model, &surfaces);
        if first_flags & SURF_DRAWTURB != 0 && wateralpha < 1.0 {
            out.push(TextureChainPlan {
                tex_idx: i,
                surfaces,
                action: ChainPlanAction::SkipTranslucentWater,
                clears_chain: false, // C: continue до очистки — вода нарисуется позже
            });
            continue;
        }
        out.push(TextureChainPlan {
            tex_idx: i,
            surfaces,
            action: ChainPlanAction::RenderAll,
            clears_chain: true,
        });
    }
    out
}

/// Планирование `R_DrawWaterSurfaces`: пусто при `wateralpha>=1`;
/// turb-проверка в C — только по ПЕРВОЙ поверхности цепочки.
pub fn plan_water_chains(
    model: &Model,
    chains: &SurfaceChains,
    wateralpha: f32,
) -> Vec<TextureChainPlan> {
    if wateralpha >= 1.0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for i in 0..model.textures.len() {
        if model.textures[i].is_none() {
            continue;
        }
        let surfaces = chains.walk_texture(i);
        if surfaces.is_empty() {
            continue;
        }
        if first_surface_flags(model, &surfaces) & SURF_DRAWTURB == 0 {
            continue;
        }
        out.push(TextureChainPlan {
            tex_idx: i,
            surfaces,
            action: ChainPlanAction::RenderWater,
            clears_chain: true,
        });
    }
    out
}

// ============================ fullbright / detail хранилища ============================

/// `fullbright_polys[MAX_TEXTURES]`: головы списков fullbright-полигонов.
/// В C полигон поверхности вставляется в голову через хак `poly->next`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FullbrightStore {
    pub by_tex: Vec<Vec<GlPoly>>,
}
impl FullbrightStore {
    pub fn new() -> Self {
        Self {
            by_tex: vec![Vec::new(); MAX_TEXTURES],
        }
    }
    pub fn push(&mut self, texnum: usize, polys: &[GlPoly]) {
        if texnum >= self.by_tex.len() {
            self.by_tex.resize(texnum + 1, Vec::new());
        }
        // C prepend-ит голову; объединяем как одну цепочку в исходном порядке
        let mut merged: Vec<GlPoly> = polys.to_vec();
        merged.extend(core::mem::take(&mut self.by_tex[texnum]));
        self.by_tex[texnum] = merged;
    }
    pub fn any(&self) -> bool {
        self.by_tex.iter().any(|v| !v.is_empty())
    }
    /// `R_RenderFullbrights`: проход i=1..MAX, очистка после отрисовки.
    pub fn drain_in_order(&mut self) -> Vec<(usize, Vec<GlPoly>)> {
        let mut out = Vec::new();
        for i in 1..self.by_tex.len() {
            if !self.by_tex[i].is_empty() {
                out.push((i, core::mem::take(&mut self.by_tex[i])));
            }
        }
        out
    }
    pub fn clear(&mut self) {
        for v in self.by_tex.iter_mut() {
            v.clear();
        }
    }
}

/// `detail_surfaces[MAX_TEXTURES]` + `mextrasurf_t::detailchain`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DetailStore {
    pub by_tex: Vec<Vec<ChainRef>>,
}
impl DetailStore {
    pub fn new() -> Self {
        Self {
            by_tex: vec![Vec::new(); MAX_TEXTURES],
        }
    }
    pub fn push(&mut self, texnum: usize, r: ChainRef) {
        if texnum >= self.by_tex.len() {
            self.by_tex.resize(texnum + 1, Vec::new());
        }
        self.by_tex[texnum].insert(0, r);
    }
    pub fn any(&self) -> bool {
        self.by_tex.iter().any(|v| !v.is_empty())
    }
    pub fn drain_in_order(&mut self) -> Vec<(usize, Vec<ChainRef>)> {
        let mut out = Vec::new();
        for i in 1..self.by_tex.len() {
            if !self.by_tex[i].is_empty() {
                out.push((i, core::mem::take(&mut self.by_tex[i])));
            }
        }
        out
    }
    pub fn clear(&mut self) {
        for v in self.by_tex.iter_mut() {
            v.clear();
        }
    }
}

/// `R_RenderFullbrights` через трейты; возвращает число групп текстур.
pub fn render_fullbrights<G: GlBackend, H: SurfaceHooks>(
    gl: &mut G,
    hooks: &mut H,
    store: &mut FullbrightStore,
    draw_enabled: bool,
    fog: Option<&FogEnv>,
) -> usize {
    if !draw_enabled {
        return 0;
    }
    if let Some(f) = fog {
        if f.fog_enabled && !f.only_client_draw {
            gl.disable("GL_FOG");
        }
    }
    gl.enable("GL_BLEND");
    gl.depth_mask(false);
    gl.disable("GL_ALPHA_TEST");
    gl.blend_func("GL_ONE", "GL_ONE");
    gl.tex_env_mode("GL_MODULATE");
    let groups = store.drain_in_order();
    let n = groups.len();
    for (texnum, polys) in &groups {
        gl.bind_texture(XASH_TEXTURE0, *texnum as i32);
        for p in polys {
            if p.flags & SURF_DRAWTURB != 0 {
                hooks.emit_water_polys(core::slice::from_ref(p), p.flags & SURF_NOCULL != 0);
            } else {
                draw_gl_poly(gl, p, 0.0, 0.0, None, fog);
            }
        }
    }
    gl.disable("GL_BLEND");
    gl.depth_mask(true);
    gl.disable("GL_ALPHA_TEST");
    gl.tex_env_mode("GL_REPLACE");
    if let Some(f) = fog {
        if f.fog_enabled && !f.only_client_draw {
            gl.enable("GL_FOG");
        }
    }
    n
}

// ============================ R_RenderDetails ============================

/// `R_RenderDetails` через трейты; возвращает число групп текстур.
pub fn render_details<G: GlBackend>(
    gl: &mut G,
    models: &[Model],
    store: &mut DetailStore,
    draw_enabled: bool,
    rendermode: i32,
    fog: Option<&FogEnv>,
) -> usize {
    if !draw_enabled {
        return 0;
    }
    if let Some(f) = fog {
        gl_setup_fog_color_for_surfaces(gl, f);
    }
    gl.enable("GL_BLEND");
    gl.blend_func("GL_DST_COLOR", "GL_SRC_COLOR");
    gl.tex_env_mode("GL_DECAL");
    let trans_alpha = rendermode == K_RENDER_TRANS_ALPHA;
    if trans_alpha {
        gl.depth_func("GL_EQUAL");
    }
    let groups = store.drain_in_order();
    let n = groups.len();
    for (texnum, refs) in &groups {
        gl.bind_texture(XASH_TEXTURE0, *texnum as i32);
        for r in refs {
            let Some(model) = models.get(r.model) else { continue };
            let Some(surf) = model.surfaces.get(r.surf) else { continue };
            let (sx, sy) = match surf.texture_index().and_then(|i| model.texture(Some(i))) {
                Some(t) => (t.xscale, t.yscale),
                None => (1.0, 1.0),
            };
            if let Some(poly) = surf.polys.first() {
                draw_gl_poly(gl, poly, sx, sy, None, fog);
            }
        }
    }
    gl.disable("GL_BLEND");
    gl.tex_env_mode("GL_REPLACE");
    if trans_alpha {
        gl.depth_func("GL_LEQUAL");
    }
    if let Some(f) = fog {
        gl_reset_fog_color(gl, f);
    }
    n
}

// ============================ VBO: вершины/индексы/текстуры ============================

/// `vbovertex_t` (без dt_tc: ветка NO_TEXTURE_MATRIX в C не собирается).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VboVertex {
    pub pos: Vec3,
    pub gl_tc: Vec2,
    pub lm_tc: Vec2,
}
pub fn polyvert_to_vbo(v: &PolyVert) -> VboVertex {
    VboVertex {
        pos: [v[0], v[1], v[2]],
        gl_tc: [v[3], v[4]],
        lm_tc: [v[5], v[6]],
    }
}

/// `vbotexture_t`: `next` — индекс узла в арене `VboState::textures`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VboTexture {
    pub indexarray: Vec<u16>,
    pub curindex: usize,
    pub len: usize,
    pub next: Option<usize>,
    pub lightmaptexturenum: usize,
    pub dlightchain: Vec<usize>,
    pub vboarray: Option<usize>,
}
/// `vboarray_t`: сплит по 65536 вершин (USHRT_MAX в C).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VboArray {
    pub glindex: u32,
    pub verts: Vec<VboVertex>,
}
impl VboArray {
    pub fn array_len(&self) -> usize {
        self.verts.len()
    }
}
/// `vbosurfdata_t`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VboSurfData {
    pub vbotexture: Option<usize>,
    pub texturenum: usize,
    pub startindex: u32,
}

/// `vbodecaldata_t` (сокр.): sparse-массив декалей + lm-цепочки.
#[derive(Debug, Clone, PartialEq)]
pub struct DecalData {
    pub numverts: Vec<i32>, // [MAX_RENDER_DECALS], -1 = клиентские массивы
    pub verts: Vec<VboVertex>,
    pub lm_heads: Vec<Vec<usize>>,
    pub decalvbo: u32,
}
impl Default for DecalData {
    fn default() -> Self {
        Self {
            numverts: vec![0; MAX_RENDER_DECALS],
            verts: vec![VboVertex::default(); MAX_RENDER_DECALS * DECAL_VERTS_CUT],
            lm_heads: Vec::new(),
            decalvbo: 0,
        }
    }
}
impl DecalData {
    pub fn new(num_lightmaps: usize) -> Self {
        Self {
            lm_heads: vec![Vec::new(); num_lightmaps],
            ..Default::default()
        }
    }
}

/// Решение `R_AddDecalVBO` по числу вершин: >8 — клиентские массивы (-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecalVboDecision {
    UseClientArrays,
    CopiedToVbo(usize),
}
pub fn decal_vbo_decision(num_verts: i32) -> DecalVboDecision {
    if num_verts > DECAL_VERTS_CUT as i32 {
        DecalVboDecision::UseClientArrays
    } else {
        DecalVboDecision::CopiedToVbo(num_verts.max(0) as usize)
    }
}

/// `R_AddDecalVBO` (данные без GL BufferSubData): копирует в sparse-массив.
pub fn add_decal_vbo(
    data: &mut DecalData,
    decal_index: usize,
    verts: &[PolyVert],
) -> RsurfResult<DecalVboDecision> {
    if decal_index >= MAX_RENDER_DECALS {
        return Err(RsurfError::SurfaceOutOfRange(decal_index));
    }
    match decal_vbo_decision(verts.len() as i32) {
        DecalVboDecision::UseClientArrays => {
            data.numverts[decal_index] = -1;
            Ok(DecalVboDecision::UseClientArrays)
        }
        DecalVboDecision::CopiedToVbo(n) => {
            for i in 0..n {
                data.verts[decal_index * DECAL_VERTS_CUT + i] = polyvert_to_vbo(&verts[i]);
            }
            data.numverts[decal_index] = n as i32;
            Ok(DecalVboDecision::CopiedToVbo(n))
        }
    }
}

/// `vbo_static_s` (сокр.).
#[derive(Debug, Clone, PartialEq)]
pub struct VboState {
    pub arrays: Vec<VboArray>,
    pub textures: Vec<VboTexture>,
    pub surfdata: Vec<VboSurfData>,
    pub decals: DecalData,
    pub dlight_index: Vec<u16>,
    pub dlight_tc: Vec<Vec2>,
    pub dlight_vbo: u32,
    pub decal_dlight_vbo: u32,
    pub minlightmap: i32,
    pub maxlightmap: i32,
    pub mintexture: i32,
    pub maxtexture: i32,
    pub minarraysplit_tex: i32,
    pub maxarraysplit_tex: i32,
    pub minarraysplit_lm: i32,
    pub maxarraysplit_lm: i32,
}
impl Default for VboState {
    fn default() -> Self {
        Self {
            arrays: Vec::new(),
            textures: Vec::new(),
            surfdata: Vec::new(),
            decals: DecalData::default(),
            dlight_index: Vec::new(),
            dlight_tc: Vec::new(),
            dlight_vbo: 0,
            decal_dlight_vbo: 0,
            minlightmap: MAX_LIGHTMAPS as i32,
            maxlightmap: 0,
            mintexture: i32::MAX,
            maxtexture: 0,
            minarraysplit_tex: i32::MAX,
            maxarraysplit_tex: 0,
            minarraysplit_lm: MAXLIGHTMAPS as i32,
            maxarraysplit_lm: 0,
        }
    }
}
impl VboState {
    pub fn reset_frame_limits(&mut self) {
        self.minlightmap = MAX_LIGHTMAPS as i32;
        self.maxlightmap = 0;
        self.mintexture = i32::MAX;
        self.maxtexture = 0;
    }
}

/// `R_ClearVBO` (данные + DeleteBuffers через трейт).
pub fn clear_vbo<G: GlBackend>(gl: &mut G, state: &mut VboState) {
    for a in &state.arrays {
        gl.delete_buffer(a.glindex);
    }
    if state.decals.decalvbo != 0 {
        gl.delete_buffer(state.decals.decalvbo);
    }
    if state.dlight_vbo != 0 {
        gl.delete_buffer(state.dlight_vbo);
    }
    if state.decal_dlight_vbo != 0 {
        gl.delete_buffer(state.decal_dlight_vbo);
    }
    *state = VboState::default();
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GenerateVboEnv {
    pub support_vbo: bool,
    pub support_multitexture: bool,
    pub support_dot3: bool,
    pub max_texture_units: i32,
}
impl Default for GenerateVboEnv {
    fn default() -> Self {
        Self {
            support_vbo: true,
            support_multitexture: true,
            support_dot3: true,
            max_texture_units: 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GenerateVboOutcome {
    pub state: VboState,
    pub maxindex: usize,
    pub bump_disabled: bool,
}

/// `R_GenerateVBO`: подсчёт в C двумя проходами (k,j,i) делается здесь одним
/// (порядок обхода и сплиты USHRT_MAX совпадают; заполнение вершин — в том же
/// проходе). GL-загрузка буферов — у вызывающего (см. NEEDS).
pub fn generate_vbo(
    model: &Model,
    numlightmaps: usize,
    env: &GenerateVboEnv,
) -> RsurfResult<GenerateVboOutcome> {
    if !env.support_vbo || !env.support_multitexture || env.max_texture_units < 2 {
        return Err(RsurfError::UnsupportedVbo);
    }
    let bump_disabled = !env.support_dot3 || env.max_texture_units < 4;
    let numtextures = model.textures.len();
    let mut state = VboState::default();
    state.decals = DecalData::new(numlightmaps);
    // базовые vbotexture[k*numtextures+j]
    for k in 0..numlightmaps {
        for _j in 0..numtextures {
            state.textures.push(VboTexture {
                lightmaptexturenum: k,
                ..Default::default()
            });
        }
    }
    state.surfdata = vec![VboSurfData::default(); model.surfaces.len()];
    state.arrays.push(VboArray::default());
    let mut cur_array = 0usize;
    let mut cur_node: Vec<usize> = (0..state.textures.len()).collect();
    for k in 0..numlightmaps {
        for j in 0..numtextures {
            let flat = k * numtextures + j;
            for i in 0..model.surfaces.len() {
                let surf = &model.surfaces[i];
                if surf.flags & (SURF_DRAWSKY | SURF_DRAWTURB | SURF_CONVEYOR | SURF_REFLECT) != 0 {
                    continue;
                }
                if surf.lightmaptexturenum != k as i32 {
                    continue;
                }
                let Some(tex_idx) = surf.texture_index() else { continue };
                let resolved = texture_random_tiling(&model.textures, tex_idx, i as i32)?;
                if resolved != j {
                    continue;
                }
                let Some(poly) = surf.polys.first() else { continue };
                let n = poly.numverts();
                if state.arrays[cur_array].verts.len() + n > USHRT_MAX {
                    state.arrays.push(VboArray::default());
                    cur_array = state.arrays.len() - 1;
                    let new_node = state.textures.len();
                    state.textures.push(VboTexture {
                        lightmaptexturenum: k,
                        vboarray: Some(cur_array),
                        ..Default::default()
                    });
                    let prev = cur_node[flat];
                    state.textures[prev].next = Some(new_node);
                    cur_node[flat] = new_node;
                    if state.minarraysplit_tex > j as i32 {
                        state.minarraysplit_tex = j as i32;
                    }
                    if state.minarraysplit_lm > k as i32 {
                        state.minarraysplit_lm = k as i32;
                    }
                    if state.maxarraysplit_tex < j as i32 + 1 {
                        state.maxarraysplit_tex = j as i32 + 1;
                    }
                    if state.maxarraysplit_lm < k as i32 + 1 {
                        state.maxarraysplit_lm = k as i32 + 1;
                    }
                }
                let node = cur_node[flat];
                let start = state.arrays[cur_array].verts.len() as u32;
                state.surfdata[i] = VboSurfData {
                    vbotexture: Some(node),
                    texturenum: j,
                    startindex: start,
                };
                for v in &poly.verts {
                    state.arrays[cur_array].verts.push(polyvert_to_vbo(v));
                }
                let add_len = 3usize * n.saturating_sub(2);
                state.textures[node].len += add_len;
                state.textures[node].vboarray = Some(cur_array);
                let need = state.textures[node].len;
                if state.textures[node].indexarray.len() < need {
                    state.textures[node].indexarray.resize(need, 0);
                }
            }
        }
    }
    let maxindex = state.textures.iter().map(|t| t.len).max().unwrap_or(0);
    state.dlight_index = vec![0u16; maxindex * 6];
    let tc_len = if state.arrays.len() > 1 {
        USHRT_MAX + 1
    } else {
        state.arrays.first().map(|a| a.verts.len()).unwrap_or(0) + 1
    };
    state.dlight_tc = vec![[0.0f32; 2]; tc_len];
    Ok(GenerateVboOutcome {
        state,
        maxindex,
        bump_disabled,
    })
}

/// Веер треугольников `0 1 2, 0 2 3, ...` от `indexbase`.
pub fn fan_triangle_indices(indexbase: u32, numverts: usize) -> Vec<u16> {
    let mut out = Vec::new();
    if numverts < 3 {
        return out;
    }
    for index in indexbase + 2..indexbase + numverts as u32 {
        out.push(indexbase as u16);
        out.push((index - 1) as u16);
        out.push(index as u16);
    }
    out
}

#[derive(Debug, Clone)]
pub struct AddSurfEnv<'a> {
    pub r_vbo_enabled: bool,
    pub buildlightmap: bool,
    pub fullbright_cvar: bool,
    pub has_lightdata: bool,
    pub framecount: i32,
    pub lightstylevalue: &'a [i32],
}

/// `R_AddSurfToVBO`. Внимание: `RebuildInPlace` из `R_CheckLightMap` в C
/// загружает текстуру на месте; здесь эта ветка считается «не динамической»
/// (индексы строятся), а загрузка — обязанность вызывающего (см. NEEDS).
pub fn add_surf_to_vbo(
    state: &mut VboState,
    model: &mut Model,
    surf_idx: usize,
    env: &AddSurfEnv,
) -> RsurfResult<bool> {
    if !env.r_vbo_enabled {
        return Ok(false);
    }
    let Some(sd) = state.surfdata.get(surf_idx).copied() else {
        return Ok(false);
    };
    let Some(node) = sd.vbotexture else {
        return Ok(false);
    };
    let Some(surf) = model.surfaces.get(surf_idx) else {
        return Err(RsurfError::SurfaceOutOfRange(surf_idx));
    };
    if surf.polys.is_empty() {
        return Ok(true);
    }
    let lm_num = surf.lightmaptexturenum;
    if state.maxlightmap < lm_num + 1 {
        state.maxlightmap = lm_num + 1;
    }
    if state.minlightmap > lm_num {
        state.minlightmap = lm_num;
    }
    let texnum = sd.texturenum as i32;
    if state.maxtexture < texnum + 1 {
        state.maxtexture = texnum + 1;
    }
    if state.mintexture > texnum {
        state.mintexture = texnum;
    }
    let build = env.buildlightmap && !env.fullbright_cvar && env.has_lightdata;
    let is_dynamic = build
        && check_lightmap(surf, env.framecount, env.lightstylevalue).kind == LightmapKind::DynamicChain;
    if is_dynamic {
        state.textures[node].dlightchain.insert(0, surf_idx);
        return Ok(true);
    }
    let numverts = surf.polys[0].numverts();
    let has_decals = surf.has_decals;
    let indexbase = sd.startindex;
    let tex = &mut state.textures[node];
    if numverts >= 3 {
        for index in indexbase + 2..indexbase + numverts as u32 {
            if tex.curindex + 2 < tex.len {
                if tex.curindex + 2 >= tex.indexarray.len() {
                    tex.indexarray.resize(tex.len, 0);
                }
                tex.indexarray[tex.curindex] = indexbase as u16;
                tex.curindex += 1;
                tex.indexarray[tex.curindex] = (index - 1) as u16;
                tex.curindex += 1;
                tex.indexarray[tex.curindex] = index as u16;
                tex.curindex += 1;
            }
        }
    }
    if has_decals {
        let lm = state.textures[node].lightmaptexturenum;
        if lm < state.decals.lm_heads.len() {
            state.decals.lm_heads[lm].insert(0, surf_idx);
        }
    }
    Ok(true)
}

// ============================ MULTITEXTURE: состояние TMU (mtst) ============================

/// `multitexturestate_s`: перестановки TMU при bump/detail (без GL-вызовов).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultiTexState {
    pub tmu_gl: i32,
    pub tmu_dt: i32,
    pub tmu_lm: i32,
    pub details_enabled: bool,
    pub bump_enabled: bool,
    pub lm: i32,
    pub dl: i32,
    pub skipbump: bool,
    pub skiptexture: bool,
    pub detail_scale: (f32, f32),
}
impl Default for MultiTexState {
    fn default() -> Self {
        Self {
            tmu_gl: 0,
            tmu_dt: -1,
            tmu_lm: 0,
            details_enabled: false,
            bump_enabled: false,
            lm: 0,
            dl: 0,
            skipbump: false,
            skiptexture: false,
            detail_scale: (1.0, 1.0),
        }
    }
}
impl MultiTexState {
    /// `R_DisableBump` (перестановка полей; GL — у вызывающего).
    pub fn disable_bump_state(&mut self) {
        if self.bump_enabled {
            self.tmu_lm = XASH_TEXTURE1;
            self.tmu_gl = XASH_TEXTURE0;
            if self.details_enabled {
                self.tmu_dt = XASH_TEXTURE2;
            }
        }
    }
    /// `R_EnableBump` (перестановка полей; GL — у вызывающего).
    pub fn enable_bump_state(&mut self, max_texture_units: i32) {
        if self.bump_enabled {
            self.tmu_lm = XASH_TEXTURE3;
            self.tmu_gl = XASH_TEXTURE2;
            self.tmu_dt = if max_texture_units <= 4 { -1 } else { XASH_TEXTURE4 };
        }
    }
    /// `R_SetDecalMode` (порядок важен): enable -> disable detail+bump.
    pub fn set_decal_mode_state(&mut self, enable: bool, max_texture_units: i32) {
        if enable {
            self.disable_bump_state();
        } else {
            self.enable_bump_state(max_texture_units);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetupVboTextureInput {
    pub bump_cvar: bool,
    pub skipbump_flag: bool,
    pub deluxe_present: bool,
    pub nm_texturenum: u16,
    pub detail_cvar: bool,
    pub dt_texturenum: u16,
    pub gl_texturenum: i32,
    pub white_texturenum: i32,
    pub lightmap_only_cvar: bool,
    pub detail_scale: (f32, f32),
    pub max_texture_units: i32,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetupVboTextureOutcome {
    pub bump_enabled: bool,
    pub details_enabled: bool,
    pub bump_changed: bool,
    pub bind_gl_texnum: i32,
}

/// `R_SetupVBOTexture` (решения + поля mtst; GL bind/enable — вызывающий).
/// Как в C: при отсутствии detail-текстуры `details_enabled` НЕ сбрасывается.
pub fn setup_vbo_texture_state(
    state: &mut MultiTexState,
    input: &SetupVboTextureInput,
) -> SetupVboTextureOutcome {
    if state.skiptexture {
        return SetupVboTextureOutcome {
            bump_enabled: state.bump_enabled,
            details_enabled: state.details_enabled,
            bump_changed: false,
            bind_gl_texnum: input.gl_texturenum,
        };
    }
    let bump_before = state.bump_enabled;
    if input.bump_cvar && !input.skipbump_flag && input.deluxe_present && input.nm_texturenum != 0 {
        if !state.bump_enabled {
            state.bump_enabled = true;
            state.enable_bump_state(input.max_texture_units);
        }
    } else {
        state.disable_bump_state();
        state.bump_enabled = false;
    }
    if input.detail_cvar && input.dt_texturenum != 0 && state.tmu_dt != -1 {
        state.details_enabled = true;
        state.detail_scale = input.detail_scale;
    }
    // else: R_DisableDetail() в C флаг details_enabled не трогает
    SetupVboTextureOutcome {
        bump_enabled: state.bump_enabled,
        details_enabled: state.details_enabled,
        bump_changed: bump_before != state.bump_enabled,
        bind_gl_texnum: if input.lightmap_only_cvar {
            input.white_texturenum
        } else {
            input.gl_texturenum
        },
    }
}

// ============================ R_LoadDeluxeMap: имя файла и парсинг .dlit ============================

/// `FS_StripExtension` + `FS_DefaultExtension(".dlit")` (приближение для плоских путей).
pub fn deluxe_filename(model_name: &str) -> String {
    let base_start = model_name.rfind('/').map(|i| i + 1).unwrap_or(0);
    let name = &model_name[base_start..];
    let stem = match name.rfind('.') {
        Some(p) if p > 0 => &name[..p],
        _ => name,
    };
    format!("{}{}", &model_name[..base_start], format!("{stem}.dlit"))
}

/// Формат QLIT: magic `"QLIT"`, i32 версия == 1, далее color24[] (по 3 байта).
pub fn parse_deluxe_map(bytes: &[u8]) -> RsurfResult<Vec<Color24>> {
    if bytes.len() < 8 {
        return Err(RsurfError::InvalidDeluxe("file too small"));
    }
    if &bytes[0..4] != b"QLIT" {
        return Err(RsurfError::InvalidDeluxe("is invalid file"));
    }
    let version = i32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if version != DELUXEMAP_VERSION {
        return Err(RsurfError::InvalidDeluxe("unsupported version"));
    }
    let payload = &bytes[8..];
    if payload.len() % 3 != 0 {
        return Err(RsurfError::InvalidDeluxe("truncated color24 data"));
    }
    Ok(payload
        .chunks_exact(3)
        .map(|c| Color24::new(c[0], c[1], c[2]))
        .collect())
}

// ============================ GL_CreateSurfaceLightmap ============================

/// `GL_CreateSurfaceLightmap`: аллокация в блоке (при переполнении —
/// upload+init+retry), сборка deluxe/lightmap в буферы состояния.
/// `Err(AllocBlockFull)` вместо Host_Error.
pub fn gl_create_surface_lightmap<G: GlBackend>(
    gl: &mut G,
    st: &mut LightmapState,
    texs: &mut LightmapTextures,
    surf: &mut Surface,
    samples: &[Color24],
    deluxe: Option<&[Color24]>,
    has_lightdata: bool,
    upload_env: &UploadEnv,
    build_env: &LightmapBuildEnv,
) -> RsurfResult<bool> {
    if !has_lightdata || surf.flags & SURF_DRAWTILED != 0 {
        return Ok(false);
    }
    let bs = upload_env.block_size.clamp(1, BLOCK_SIZE_MAX);
    let (smax, tmax) = surface_sample_counts(surf, build_env.lm_sample_size);
    let alloc = match st.alloc_block(smax, tmax, bs) {
        Some(x) => x,
        None => {
            lm_upload_block(gl, st, texs, false, upload_env)?;
            st.init_block();
            st.alloc_block(smax, tmax, bs).ok_or(RsurfError::AllocBlockFull)?
        }
    };
    let (lx, ly) = alloc;
    surf.light_s = lx;
    surf.light_t = ly;
    surf.lightmaptexturenum = st.current_lightmap_texture as i32;
    if let Some(dm) = deluxe {
        if !dm.is_empty() {
            let off = st.buffer_offset(lx, ly, bs);
            if off >= st.deluxemap_buffer.len() {
                return Err(RsurfError::DestTooSmall);
            }
            build_deluxe_into(surf, samples, dm, build_env, &mut st.deluxemap_buffer[off..], (bs * 4) as usize)?;
        }
    }
    set_cache_state(surf, build_env.lightstylevalue);
    let off = st.buffer_offset(lx, ly, bs);
    if off >= st.lightmap_buffer.len() {
        return Err(RsurfError::DestTooSmall);
    }
    build_lightmap_into(
        surf,
        samples,
        build_env,
        &mut st.lightmap_buffer[off..],
        (bs * 4) as usize,
        None,
    )?;
    Ok(true)
}

/// Срезанный сэмпл-нарез для создания карты (клон — чтобы снять borrow модели).
pub fn surface_samples_cloned(model: &Model, surf: &Surface, lm_sample_size: i32) -> Vec<Color24> {
    let need = surface_sample_size(surf, lm_sample_size) * surf.num_styles().max(1);
    let all = model.surface_samples(surf);
    all.iter().take(need.max(1)).copied().collect()
}

// ============================ GL_BuildLightmaps / GL_RebuildLightmaps ============================

#[derive(Debug, Clone)]
pub struct BuildLightmapsEnv<'a> {
    pub block_size: i32,
    pub lm_sample_size: i32,
    pub lightstylevalue: &'a [i32],
    pub tex_gamma: &'a [u8; 256],
    pub large_lightmaps: bool,
    pub dlight_texture: i32,
    pub dlight_texture2: i32,
    pub is_q1_bsp: bool,
    pub keep_tjunctions: bool,
    pub sky_sphere: bool,
}
impl<'a> BuildLightmapsEnv<'a> {
    pub fn upload_env(&self, has_deluxemap: bool) -> UploadEnv {
        UploadEnv {
            block_size: self.block_size,
            large_lightmaps: self.large_lightmaps,
            dlight_texture: self.dlight_texture,
            dlight_texture2: self.dlight_texture2,
            is_q1_bsp: self.is_q1_bsp,
            has_deluxemap,
        }
    }
    pub fn build_env(&self) -> LightmapBuildEnv<'a> {
        LightmapBuildEnv {
            lm_sample_size: self.lm_sample_size,
            lightstylevalue: self.lightstylevalue,
            tex_gamma: self.tex_gamma,
        }
    }
    pub fn subdivide_ctx(&self) -> SubdivideCtx {
        SubdivideCtx {
            block_size: self.block_size,
            lm_sample_size: self.lm_sample_size,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BuildLightmapsStats {
    pub surfaces: usize,
    pub polys_built: usize,
    pub colin_elim: usize,
    pub uploaded_texnum: i32,
}

fn create_for_model<G: GlBackend>(
    gl: &mut G,
    st: &mut LightmapState,
    texs: &mut LightmapTextures,
    model: &mut Model,
    env: &BuildLightmapsEnv,
) -> RsurfResult<usize> {
    let mut created = 0usize;
    let build_env = env.build_env();
    for si in 0..model.surfaces.len() {
        let (samples, deluxe, has_lm) = {
            let surf = &model.surfaces[si];
            (
                surface_samples_cloned(model, surf, env.lm_sample_size),
                model.surface_deluxe(surf).to_vec(),
                model.has_lightdata,
            )
        };
        let has_deluxe = !deluxe.is_empty();
        let upload_env = env.upload_env(has_deluxe);
        let deluxe_ref = if deluxe.is_empty() { None } else { Some(deluxe.as_slice()) };
        let surf = &mut model.surfaces[si];
        if gl_create_surface_lightmap(gl, st, texs, surf, &samples, deluxe_ref, has_lm, &upload_env, &build_env)? {
            created += 1;
        }
    }
    Ok(created)
}

/// `GL_BuildLightmaps`: полный цикл по всем brush-моделям (пропуск `*`-подмоделей).
pub fn gl_build_lightmaps<G: GlBackend>(
    gl: &mut G,
    st: &mut LightmapState,
    texs: &mut LightmapTextures,
    chains: &mut SurfaceChains,
    models: &mut [Model],
    env: &BuildLightmapsEnv,
    animate_light: &dyn Fn(),
    client_build: Option<&dyn Fn()>,
) -> RsurfResult<BuildLightmapsStats> {
    let mut stats = BuildLightmapsStats::default();
    free_textures_until_zero(gl, &texs.textures.clone());
    free_textures_until_zero(gl, &texs.mirrors.clone());
    free_textures_until_zero(gl, &texs.deluxe.clone());
    *texs = LightmapTextures::default();
    chains.clear_sky();
    st.framecount = 1;
    st.visframecount = 1;
    st.current_lightmap_texture = 0;
    st.n_colin_elim = 0;
    animate_light();
    st.init_block();
    let ctx = env.subdivide_ctx();
    for mi in 0..models.len() {
        if models[mi].is_submodel || !models[mi].is_brush {
            continue;
        }
        for si in 0..models[mi].surfaces.len() {
            models[mi].surfaces[si].has_decals = false;
            models[mi].surfaces[si].visframe = 0;
        }
        let (samples_all, deluxe_all, has_lm_all): (Vec<Vec<Color24>>, Vec<Vec<Color24>>, Vec<bool>) = {
            let m = &models[mi];
            let s: Vec<Vec<Color24>> = m
                .surfaces
                .iter()
                .map(|sf| surface_samples_cloned(m, sf, env.lm_sample_size))
                .collect();
            let d: Vec<Vec<Color24>> = m.surfaces.iter().map(|sf| m.surface_deluxe(sf).to_vec()).collect();
            let h = vec![m.has_lightdata; m.surfaces.len()];
            (s, d, h)
        };
        let build_env = env.build_env();
        for si in 0..models[mi].surfaces.len() {
            let has_deluxe = !deluxe_all[si].is_empty();
            let upload_env = env.upload_env(has_deluxe);
            let dref = if deluxe_all[si].is_empty() {
                None
            } else {
                Some(deluxe_all[si].as_slice())
            };
            let surf = &mut models[mi].surfaces[si];
            if gl_create_surface_lightmap(gl, st, texs, surf, &samples_all[si], dref, has_lm_all[si], &upload_env, &build_env)? {
                stats.surfaces += 1;
            }
            let flags = models[mi].surfaces[si].flags;
            if flags & SURF_DRAWTURB != 0 {
                continue;
            }
            if flags & SURF_DRAWSKY != 0 && env.sky_sphere {
                continue;
            }
            let outcome = gl_build_polygon_from_surface(&models[mi], si, env.keep_tjunctions, &ctx)?;
            st.n_colin_elim += outcome.n_colin_elim;
            if let Some(poly) = outcome.poly {
                models[mi].surfaces[si].polys.push(poly);
                stats.polys_built += 1;
            }
        }
        for leaf in models[mi].leafs.iter_mut().skip(1) {
            leaf.visframe = 0;
        }
        for node in models[mi].nodes.iter_mut() {
            node.visframe = 0;
        }
    }
    let upload_env = env.upload_env(false);
    stats.uploaded_texnum = lm_upload_block(gl, st, texs, false, &upload_env)?;
    if let Some(cb) = client_build {
        cb();
    }
    stats.colin_elim = st.n_colin_elim;
    Ok(stats)
}

/// `GL_RebuildLightmaps`: только пересоздание карт (без постройки полигонов).
pub fn gl_rebuild_lightmaps<G: GlBackend>(
    gl: &mut G,
    st: &mut LightmapState,
    texs: &mut LightmapTextures,
    models: &mut [Model],
    env: &BuildLightmapsEnv,
    has_world: bool,
    animate_light: &dyn Fn(),
    client_build: Option<&dyn Fn()>,
) -> RsurfResult<BuildLightmapsStats> {
    let mut stats = BuildLightmapsStats::default();
    if !has_world {
        return Ok(stats);
    }
    free_textures_until_zero(gl, &texs.textures.clone());
    free_textures_until_zero(gl, &texs.deluxe.clone());
    texs.textures = [0; MAX_LIGHTMAPS];
    texs.deluxe = [0; MAX_LIGHTMAPS];
    st.current_lightmap_texture = 0;
    animate_light();
    st.init_block();
    for mi in 0..models.len() {
        if models[mi].is_submodel || !models[mi].is_brush {
            continue;
        }
        stats.surfaces += create_for_model(gl, st, texs, &mut models[mi], env)?;
    }
    let upload_env = env.upload_env(false);
    stats.uploaded_texnum = lm_upload_block(gl, st, texs, false, &upload_env)?;
    if let Some(cb) = client_build {
        cb();
    }
    Ok(stats)
}

// ============================ R_RenderBrushPoly: классификация ============================

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrushPolyEnv<'a> {
    pub is_world_entity: bool,
    pub sky_sphere: bool,
    pub normal_pass: bool,
    pub has_mirror_texturenum: bool,
    pub fb_texturenum: u16,
    pub dt_texturenum: u16,
    pub gray_detail_texnum: usize,
    pub fog_active: bool,
    pub rendermode: i32,
    pub detail_textures_cvar: bool,
    pub r_dynamic: bool,
    pub lighting_extended: bool,
    pub framecount: i32,
    pub lightstylevalue: &'a [i32],
}
impl<'a> Default for BrushPolyEnv<'a> {
    fn default() -> Self {
        Self {
            is_world_entity: true,
            sky_sphere: false,
            normal_pass: true,
            has_mirror_texturenum: false,
            fb_texturenum: 0,
            dt_texturenum: 0,
            gray_detail_texnum: 0,
            fog_active: false,
            rendermode: K_RENDER_NORMAL,
            detail_textures_cvar: false,
            r_dynamic: true,
            lighting_extended: false,
            framecount: 0,
            lightstylevalue: &[],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BrushPolyAction {
    SkyEmitLayers,
    SkySkip,
    Water { mirror: bool },
    Normal { mirror: bool },
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LightmapDisposition {
    None,
    StaticChain,
    DynamicChain,
    RebuildInPlaceStaticChain,
}
#[derive(Debug, Clone, PartialEq)]
pub struct BrushPolyPlan {
    pub action: BrushPolyAction,
    pub count_world_poly: bool,
    pub fullbright_tex: Option<usize>,
    pub detail_tex: Option<usize>,
    pub detail_is_gray_stub: bool,
    pub lightmap: LightmapDisposition,
}

/// Чистая классификация `R_RenderBrushPoly` (все ветки и ранние return).
pub fn classify_brush_poly(surf: &Surface, env: &BrushPolyEnv) -> BrushPolyPlan {
    let mut plan = BrushPolyPlan {
        action: BrushPolyAction::Normal { mirror: false },
        count_world_poly: env.is_world_entity,
        fullbright_tex: None,
        detail_tex: None,
        detail_is_gray_stub: false,
        lightmap: LightmapDisposition::None,
    };
    if surf.flags & SURF_DRAWSKY != 0 {
        plan.action = if env.sky_sphere {
            BrushPolyAction::SkyEmitLayers
        } else {
            BrushPolyAction::SkySkip
        };
        return plan;
    }
    let is_mirror = env.normal_pass && surf.flags & SURF_REFLECT != 0 && env.has_mirror_texturenum;
    if surf.flags & SURF_DRAWTURB != 0 {
        plan.action = BrushPolyAction::Water { mirror: is_mirror };
        return plan;
    }
    plan.action = BrushPolyAction::Normal { mirror: is_mirror };
    if env.fb_texturenum != 0 {
        plan.fullbright_tex = Some(env.fb_texturenum as usize);
    }
    if env.detail_textures_cvar {
        if env.fog_active {
            if env.rendermode != K_RENDER_TRANS_TEXTURE {
                if env.dt_texturenum != 0 {
                    plan.detail_tex = Some(env.dt_texturenum as usize);
                } else {
                    plan.detail_tex = Some(env.gray_detail_texnum);
                    plan.detail_is_gray_stub = true;
                }
            }
        } else if env.dt_texturenum != 0 {
            plan.detail_tex = Some(env.dt_texturenum as usize);
        }
    }
    if surf.flags & SURF_REFLECT != 0 && env.normal_pass && env.lighting_extended {
        return plan; // зеркало: без световой карты
    }
    if surf.flags & SURF_DRAWTILED != 0 {
        return plan;
    }
    // проверка модификации световых стилей + dlightframe (goto dynamic/:)
    let mut maps = 0usize;
    let mut changed = false;
    while maps < MAXLIGHTMAPS && surf.styles[maps] != LS_NONE {
        let cur = env
            .lightstylevalue
            .get(surf.styles[maps] as usize)
            .copied()
            .unwrap_or(0);
        if cur != surf.cached_light[maps] {
            changed = true;
            break;
        }
        maps += 1;
    }
    if maps == MAXLIGHTMAPS {
        maps -= 1;
    }
    let mut goto_dynamic = changed;
    if surf.dlightframe == env.framecount {
        goto_dynamic = true;
    }
    let is_dynamic = goto_dynamic && env.r_dynamic;
    if !is_dynamic {
        plan.lightmap = LightmapDisposition::StaticChain;
        return plan;
    }
    if (surf.styles[maps] >= 32 || surf.styles[maps] == 0) && surf.dlightframe != env.framecount {
        plan.lightmap = LightmapDisposition::RebuildInPlaceStaticChain;
    } else {
        plan.lightmap = LightmapDisposition::DynamicChain;
    }
    plan
}

// ============================ R_RenderBrushPoly (исполнение через трейты) ============================

#[derive(Debug, Clone)]
pub struct RenderBrushPolyEnv<'a> {
    pub brush: BrushPolyEnv<'a>,
    pub anim_ctx: TextureAnimCtx,
    pub fog: Option<&'a FogEnv>,
    pub conveyor: Option<ConveyorCtx>,
    pub lm_sample_size: i32,
    pub tex_gamma: &'a [u8; 256],
    pub has_lightdata: bool,
}

/// Исполнение плана `classify_brush_poly`: sky/water hooks, bind текстуры,
/// draw первого полигона, fullbright/detail стеки, цепочки световых карт,
/// in-place перестройка карты при RebuildInPlace (TexSubImage через трейт).
pub fn render_brush_poly<G: GlBackend, H: SurfaceHooks>(
    gl: &mut G,
    hooks: &mut H,
    model: &mut Model,
    model_idx: usize,
    surf_idx: usize,
    chains: &mut SurfaceChains,
    fullbrights: &mut FullbrightStore,
    details: &mut DetailStore,
    texs: &LightmapTextures,
    env: &RenderBrushPolyEnv,
) -> RsurfResult<BrushPolyPlan> {
    let surf_clone = model
        .surfaces
        .get(surf_idx)
        .ok_or(RsurfError::SurfaceOutOfRange(surf_idx))?
        .clone();
    let resolved_tex: Option<TextureDef> = match surf_clone.texture_index() {
        Some(ti) => {
            let ri = texture_animation(&model.textures, ti, surf_idx as i32, &env.anim_ctx)?;
            model.texture(Some(ri)).cloned()
        }
        None => None,
    };
    let plan = classify_brush_poly(&surf_clone, &env.brush);
    let cref = ChainRef::new(model_idx, surf_idx);
    match plan.action {
        BrushPolyAction::SkyEmitLayers => {
            hooks.emit_sky_layers(surf_idx, &surf_clone);
        }
        BrushPolyAction::SkySkip => {}
        BrushPolyAction::Water { mirror } => {
            if mirror {
                hooks.begin_draw_mirror(&surf_clone);
            }
            if let Some(t) = &resolved_tex {
                gl.bind_texture(XASH_TEXTURE0, t.gl_texturenum);
            }
            let polys = model.surfaces[surf_idx].polys.clone();
            hooks.emit_water_polys(&polys, surf_clone.flags & SURF_NOCULL != 0);
            if mirror {
                hooks.end_draw_mirror();
            }
        }
        BrushPolyAction::Normal { mirror } => {
            if mirror {
                let mt = model.surf_info(surf_idx).mirrortexturenum;
                gl.bind_texture(XASH_TEXTURE0, mt);
            } else if let Some(t) = &resolved_tex {
                gl.bind_texture(XASH_TEXTURE0, t.gl_texturenum);
            }
            if let Some(fb) = plan.fullbright_tex {
                let polys = model.surfaces[surf_idx].polys.clone();
                fullbrights.push(fb, &polys);
            }
            if let Some(dt) = plan.detail_tex {
                details.push(dt, cref);
            }
            if mirror {
                hooks.begin_draw_mirror(&surf_clone);
            }
            if let Some(poly) = model.surfaces[surf_idx].polys.first().cloned() {
                draw_gl_poly(gl, &poly, 0.0, 0.0, env.conveyor.as_ref(), env.fog);
            }
            if mirror {
                hooks.end_draw_mirror();
            }
            hooks.draw_surface_decals(surf_idx, &surf_clone);
            let lm_num = surf_clone.lightmaptexturenum.max(0) as usize;
            match plan.lightmap {
                LightmapDisposition::None => {}
                LightmapDisposition::StaticChain => chains.push_lightmap(lm_num, cref),
                LightmapDisposition::DynamicChain => chains.push_dynamic(cref),
                LightmapDisposition::RebuildInPlaceStaticChain => {
                    if lm_num >= MAX_LIGHTMAPS {
                        return Err(RsurfError::TextureOutOfRange(lm_num));
                    }
                    let (mut smax, mut tmax) =
                        surface_sample_counts(&surf_clone, env.lm_sample_size);
                    let samples = surface_samples_cloned(model, &surf_clone, env.lm_sample_size);
                    let deluxe = model.surface_deluxe(&surf_clone).to_vec();
                    let build_env = LightmapBuildEnv {
                        lm_sample_size: env.lm_sample_size,
                        lightstylevalue: env.brush.lightstylevalue,
                        tex_gamma: env.tex_gamma,
                    };
                    let mut temp: Vec<u8>;
                    if smax < LM_TEMP_MAX && tmax < LM_TEMP_MAX {
                        temp = vec![0u8; (smax.max(0) * tmax.max(0) * 4) as usize];
                        if env.has_lightdata && !deluxe.is_empty() && texs.deluxe[lm_num] != 0 {
                            build_deluxe_into(&surf_clone, &samples, &deluxe, &build_env, &mut temp, (smax * 4) as usize)?;
                            gl.bind_texture(XASH_TEXTURE0, texs.deluxe[lm_num]);
                            gl.tex_sub_image2d(surf_clone.light_s, surf_clone.light_t, smax, tmax, &temp.clone());
                        }
                        build_lightmap_into(&surf_clone, &samples, &build_env, &mut temp, (smax * 4) as usize, None)?;
                    } else {
                        smax = smax.min(LM_TEMP_MAX);
                        tmax = tmax.min(LM_TEMP_MAX);
                        temp = vec![255u8; (smax.max(0) * tmax.max(0) * 4) as usize];
                    }
                    set_cache_state(&mut model.surfaces[surf_idx], env.brush.lightstylevalue);
                    gl.bind_texture(XASH_TEXTURE0, texs.textures[lm_num]);
                    gl.tex_sub_image2d(surf_clone.light_s, surf_clone.light_t, smax, tmax, &temp);
                    chains.push_lightmap(lm_num, cref);
                }
            }
        }
    }
    Ok(plan)
}

// ============================ R_BlendLightmaps: план и исполнение ============================

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlendEnv {
    pub r_dynamic: bool,
    pub block_size: i32,
    pub lm_sample_size: i32,
}
#[derive(Debug, Clone, PartialEq)]
pub enum BlendStep {
    StaticPass { lightmap: usize, surfaces: Vec<ChainRef> },
    Alloc { surf: ChainRef, x: i32, y: i32 },
    Flush { surfaces: Vec<ChainRef> },
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BlendPlan {
    pub steps: Vec<BlendStep>,
}

/// Планирование `R_BlendLightmaps`: статические проходы по головам + динамический
/// проход с alloc/flush при переполнении блока (логика `newsurf` в C).
/// Мутирует аллокатор состояния (как вызовы LM_AllocBlock в C).
pub fn plan_blend_lightmaps(
    models: &[Model],
    chains: &SurfaceChains,
    st: &mut LightmapState,
    env: &BlendEnv,
) -> RsurfResult<BlendPlan> {
    let mut plan = BlendPlan::default();
    for (lm, head) in chains.lightmap_heads.iter().enumerate() {
        if !head.is_empty() {
            plan.steps.push(BlendStep::StaticPass {
                lightmap: lm,
                surfaces: head.clone(),
            });
        }
    }
    if !env.r_dynamic {
        return Ok(plan);
    }
    let dyn_chain = chains.walk_dynamic();
    if dyn_chain.is_empty() {
        return Ok(plan);
    }
    st.init_block();
    let mut batch_start = 0usize;
    for (pos, cref) in dyn_chain.iter().enumerate() {
        let model = models
            .get(cref.model)
            .ok_or(RsurfError::SurfaceOutOfRange(cref.surf))?;
        let surf = model
            .surfaces
            .get(cref.surf)
            .ok_or(RsurfError::SurfaceOutOfRange(cref.surf))?;
        let (smax, tmax) = surface_sample_counts(surf, env.lm_sample_size);
        match st.alloc_block(smax, tmax, env.block_size) {
            Some((x, y)) => plan.steps.push(BlendStep::Alloc { surf: *cref, x, y }),
            None => {
                plan.steps.push(BlendStep::Flush {
                    surfaces: dyn_chain[batch_start..pos].to_vec(),
                });
                st.init_block();
                let (x, y) = st
                    .alloc_block(smax, tmax, env.block_size)
                    .ok_or(RsurfError::AllocBlockFull)?;
                plan.steps.push(BlendStep::Alloc { surf: *cref, x, y });
                batch_start = pos;
            }
        }
    }
    if batch_start < dyn_chain.len() {
        plan.steps.push(BlendStep::Flush {
            surfaces: dyn_chain[batch_start..].to_vec(),
        });
    }
    Ok(plan)
}

#[derive(Debug, Clone)]
pub struct BlendLightmapsEnv<'a> {
    pub fullbright_cvar: bool,
    pub has_lightdata: bool,
    pub rendermode: Option<i32>,
    pub effects: u32,
    pub r_lightmap_cvar: bool,
    pub overbright: i32,
    pub draw_trans: bool,
    pub r_dynamic: bool,
    pub block_size: i32,
    pub lm_sample_size: i32,
    pub lightstylevalue: &'a [i32],
    pub tex_gamma: &'a [u8; 256],
    pub dyn_call: Option<DynLightCall<'a>>,
    pub upload: UploadEnv,
    pub fog: Option<&'a FogEnv>,
}

/// `R_BlendLightmaps` через трейты: план строится, затем шаги исполняются
/// с реальным пересчётом аллокатора (init+replay alloc) и сборкой байтов.
pub fn blend_lightmaps<G: GlBackend>(
    gl: &mut G,
    st: &mut LightmapState,
    texs: &LightmapTextures,
    models: &mut [Model],
    chains: &SurfaceChains,
    env: &BlendLightmapsEnv,
) -> RsurfResult<BlendPlan> {
    let empty = BlendPlan::default();
    if !r_has_lightmap(&HasLightmapEnv {
        fullbright_cvar: env.fullbright_cvar,
        has_lightdata: env.has_lightdata,
        rendermode: env.rendermode,
        effects: env.effects,
    }) {
        return Ok(empty);
    }
    if let Some(f) = env.fog {
        gl_setup_fog_color_for_surfaces(gl, f);
    }
    if !env.r_lightmap_cvar {
        gl.enable("GL_BLEND");
        if !env.draw_trans {
            gl.depth_mask(false);
            gl.depth_func("GL_EQUAL");
        }
        gl.disable("GL_ALPHA_TEST");
        if env.overbright == 1 {
            let v = 1.0f32 / 1.5;
            gl.color4f(v, v, v, 1.0);
        }
        if env.overbright != 0 {
            gl.blend_func("GL_DST_COLOR", "GL_SRC_COLOR");
        } else {
            gl.blend_func("GL_ZERO", "GL_SRC_COLOR");
        }
        gl.tex_env_mode("GL_MODULATE");
    }
    let plan = plan_blend_lightmaps(
        models,
        chains,
        st,
        &BlendEnv {
            r_dynamic: env.r_dynamic,
            block_size: env.block_size,
            lm_sample_size: env.lm_sample_size,
        },
    )?;
    // replay: аллокатор заново, чтобы высоты upload соответствовали flush-точкам
    st.init_block();
    let build_env = LightmapBuildEnv {
        lm_sample_size: env.lm_sample_size,
        lightstylevalue: env.lightstylevalue,
        tex_gamma: env.tex_gamma,
    };
    let bs = env.block_size.clamp(1, BLOCK_SIZE_MAX);
    for step in &plan.steps {
        match step {
            BlendStep::StaticPass { lightmap, surfaces } => {
                if *lightmap < texs.textures.len() {
                    gl.bind_texture(XASH_TEXTURE0, texs.textures[*lightmap]);
                }
                for cref in surfaces {
                    if let Some(model) = models.get(cref.model) {
                        if let Some(surf) = model.surfaces.get(cref.surf) {
                            draw_gl_poly_chain(gl, &surf.polys, 0.0, 0.0);
                        }
                    }
                }
            }
            BlendStep::Alloc { surf: cref, x, y } => {
                let (smax, tmax) = {
                    let model = &mut models[cref.model];
                    let (s, t) = surface_sample_counts(&model.surfaces[cref.surf], env.lm_sample_size);
                    let extra = model.surf_info_mut(cref.surf);
                    extra.dlight_s = *x;
                    extra.dlight_t = *y;
                    (s, t)
                };
                let _ = st.alloc_block(smax, tmax, bs);
                let samples = {
                    let model = &models[cref.model];
                    surface_samples_cloned(model, &model.surfaces[cref.surf], env.lm_sample_size)
                };
                let surf_snapshot = models[cref.model].surfaces[cref.surf].clone();
                let off = st.buffer_offset(*x, *y, bs);
                if off < st.lightmap_buffer.len() {
                    let dyn_call = if surf_snapshot.dlightframe == st.framecount {
                        env.dyn_call.as_ref()
                    } else {
                        None
                    };
                    build_lightmap_into(
                        &surf_snapshot,
                        &samples,
                        &build_env,
                        &mut st.lightmap_buffer[off..],
                        (bs * 4) as usize,
                        dyn_call,
                    )?;
                }
            }
            BlendStep::Flush { surfaces } => {
                let tex = if env.upload.large_lightmaps {
                    env.upload.dlight_texture2
                } else {
                    env.upload.dlight_texture
                };
                gl.bind_texture(XASH_TEXTURE0, tex);
                lm_upload_dynamic_block(gl, st, &env.upload);
                for cref in surfaces {
                    let model = &models[cref.model];
                    let Some(surf) = model.surfaces.get(cref.surf) else { continue };
                    let extra = model.surf_info(cref.surf);
                    let so = (surf.light_s - extra.dlight_s) as f32 / bs as f32;
                    let to = (surf.light_t - extra.dlight_t) as f32 / bs as f32;
                    draw_gl_poly_chain(gl, &surf.polys, so, to);
                }
            }
        }
    }
    if !env.r_lightmap_cvar {
        gl.disable("GL_BLEND");
        if !env.draw_trans {
            gl.depth_mask(true);
            gl.depth_func("GL_LEQUAL");
        }
        gl.disable("GL_ALPHA_TEST");
        gl.tex_env_mode("GL_REPLACE");
    }
    if let Some(f) = env.fog {
        gl_reset_fog_color(gl, f);
    }
    Ok(plan)
}

// ============================ R_DrawTextureChains / R_DrawWaterSurfaces (исполнение) ============================

pub struct DrawTextureChainsEnv<'a> {
    pub skytexturenum: i32,
    pub sky_sphere: bool,
    pub wateralpha: f32,
    pub render: RenderBrushPolyEnv<'a>,
}

/// `R_DrawTextureChains`: sky-chain -> per-texture планы -> очистка голов.
pub fn draw_texture_chains<G: GlBackend, H: SurfaceHooks>(
    gl: &mut G,
    hooks: &mut H,
    model: &mut Model,
    model_idx: usize,
    chains: &mut SurfaceChains,
    fullbrights: &mut FullbrightStore,
    details: &mut DetailStore,
    texs: &LightmapTextures,
    env: &DrawTextureChainsEnv,
) -> RsurfResult<Vec<TextureChainPlan>> {
    gl.color4ub(255, 255, 255, 255);
    if let Some(f) = env.render.fog {
        gl_setup_fog_color_for_surfaces(gl, f);
    }
    for cref in chains.walk_sky() {
        hooks.add_sky_box_surface(cref.surf);
    }
    let plans = plan_texture_chains(model, chains, env.skytexturenum, env.sky_sphere, env.wateralpha);
    for plan in &plans {
        match &plan.action {
            ChainPlanAction::SkySphereDrawn => {
                let idxs: Vec<usize> = plan.surfaces.iter().map(|r| r.surf).collect();
                hooks.draw_sky_chain(&idxs);
            }
            ChainPlanAction::RenderAll => {
                for cref in &plan.surfaces {
                    if cref.model != model_idx {
                        continue;
                    }
                    render_brush_poly(gl, hooks, model, model_idx, cref.surf, chains, fullbrights, details, texs, &env.render)?;
                }
            }
            _ => {}
        }
        if plan.clears_chain {
            chains.take_texture(plan.tex_idx);
        }
    }
    if let Some(f) = env.render.fog {
        gl_reset_fog_color(gl, f);
    }
    Ok(plans)
}

/// `R_DrawWaterSurfaces`: полупрозрачная вода из сохранённых цепочек.
pub fn draw_water_surfaces<G: GlBackend, H: SurfaceHooks>(
    gl: &mut G,
    hooks: &mut H,
    model: &Model,
    chains: &mut SurfaceChains,
    wateralpha: f32,
    draw_world: bool,
    only_client_draw: bool,
) -> Vec<TextureChainPlan> {
    if !draw_world || only_client_draw || wateralpha >= 1.0 {
        return Vec::new();
    }
    gl.enable("GL_BLEND");
    gl.depth_mask(false);
    gl.disable("GL_ALPHA_TEST");
    gl.blend_func("GL_SRC_ALPHA", "GL_ONE_MINUS_SRC_ALPHA");
    gl.tex_env_mode("GL_MODULATE");
    gl.color4f(1.0, 1.0, 1.0, wateralpha);
    let plans = plan_water_chains(model, chains, wateralpha);
    for plan in &plans {
        if let Some(Some(t)) = model.textures.get(plan.tex_idx) {
            gl.bind_texture(XASH_TEXTURE0, t.gl_texturenum);
        }
        for cref in &plan.surfaces {
            if cref.model != 0 {
                continue;
            }
            if let Some(surf) = model.surfaces.get(cref.surf) {
                hooks.emit_water_polys(&surf.polys, surf.flags & SURF_NOCULL != 0);
            }
        }
        if plan.clears_chain {
            chains.take_texture(plan.tex_idx);
        }
    }
    gl.disable("GL_BLEND");
    gl.depth_mask(true);
    gl.disable("GL_ALPHA_TEST");
    gl.tex_env_mode("GL_REPLACE");
    gl.color4ub(255, 255, 255, 255);
    plans
}

// ============================ R_RecursiveWorldNode / R_DrawWorldTopView ============================

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldWalkCtx {
    pub frustum: [Plane; 6],
    pub clip_flags: u32,
    pub modelorg: Vec3,
    pub framecount: i32,
    pub visframecount: i32,
    pub sky_sphere: bool,
    pub model_index: usize,
}
impl Default for WorldWalkCtx {
    fn default() -> Self {
        Self {
            frustum: [Plane::default(); 6],
            clip_flags: 0,
            modelorg: [0.0; 3],
            framecount: 0,
            visframecount: 0,
            sky_sphere: false,
            model_index: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WorldWalkStats {
    pub leafs: usize,
    pub sky_chained: usize,
    pub texture_chained: usize,
    pub vbo_added: usize,
    pub efrag_leafs: usize,
    pub culled_surfaces: usize,
}

fn clip_node_flags(minmaxs: &[f32; 6], frustum: &[Plane; 6], clipflags: u32) -> Option<u32> {
    let mut flags = clipflags;
    if flags == 0 {
        return Some(flags);
    }
    let mins: Vec3 = [minmaxs[0], minmaxs[1], minmaxs[2]];
    let maxs: Vec3 = [minmaxs[3], minmaxs[4], minmaxs[5]];
    for i in 0..6 {
        if flags & (1u32 << i) == 0 {
            continue;
        }
        let clipped = box_on_plane_side(&mins, &maxs, &frustum[i]);
        if clipped == 2 {
            return None;
        }
        if clipped == 1 {
            flags &= !(1u32 << i);
        }
    }
    Some(flags)
}

/// `R_RecursiveWorldNode`: front-to-back рекурсия, маркировка leaf-поверхностей,
/// sky/VBO/texture цепочки (R_CullSurface — hook).
pub fn recursive_world_node(
    model: &mut Model,
    chains: &mut SurfaceChains,
    hooks: &mut dyn SurfaceHooks,
    node: NodeRef,
    ctx: &WorldWalkCtx,
    vbo: Option<&mut VboState>,
    add_env: Option<&AddSurfEnv>,
    stats: &mut WorldWalkStats,
) -> RsurfResult<()> {
    recursive_inner(model, chains, hooks, node, ctx, ctx.clip_flags, vbo, add_env, stats, 0)
}

fn recursive_inner(
    model: &mut Model,
    chains: &mut SurfaceChains,
    hooks: &mut dyn SurfaceHooks,
    node_ref: NodeRef,
    ctx: &WorldWalkCtx,
    clipflags_in: u32,
    mut vbo: Option<&mut VboState>,
    add_env: Option<&AddSurfEnv>,
    stats: &mut WorldWalkStats,
    depth: usize,
) -> RsurfResult<()> {
    if depth > 10_000 {
        return Err(RsurfError::DepthLimit);
    }
    let mut clipflags = clipflags_in;
    match node_ref {
        NodeRef::Leaf(leaf_idx) => {
            let leaf = model
                .leafs
                .get(leaf_idx)
                .ok_or(RsurfError::LeafOutOfRange(leaf_idx))?
                .clone();
            if leaf.contents == CONTENTS_SOLID {
                return Ok(());
            }
            if leaf.visframe != ctx.visframecount {
                return Ok(());
            }
            match clip_node_flags(&leaf.minmaxs, &ctx.frustum, clipflags) {
                Some(f) => clipflags = f,
                None => return Ok(()),
            }
            let _ = clipflags;
            for &si in &leaf.marksurfaces {
                if let Some(s) = model.surfaces.get_mut(si) {
                    s.visframe = ctx.framecount;
                }
            }
            if leaf.has_efrags {
                hooks.store_efrags(leaf_idx);
                stats.efrag_leafs += 1;
            }
            stats.leafs += 1;
            Ok(())
        }
        NodeRef::Node(node_idx) => {
            let node = model
                .nodes
                .get(node_idx)
                .ok_or(RsurfError::NodeOutOfRange(node_idx))?
                .clone();
            if node.contents == CONTENTS_SOLID {
                return Ok(());
            }
            if node.visframe != ctx.visframecount {
                return Ok(());
            }
            match clip_node_flags(&node.minmaxs, &ctx.frustum, clipflags) {
                Some(f) => clipflags = f,
                None => return Ok(()),
            }
            let dot = plane_diff(&ctx.modelorg, &node.plane);
            let side = if dot >= 0.0 { 0usize } else { 1usize };
            recursive_inner(
                model,
                chains,
                hooks,
                node.children[side],
                ctx,
                clipflags,
                vbo.as_mut().map(|b| &mut **b),
                add_env,
                stats,
                depth + 1,
            )?;
            for surf_idx in node.firstsurface..node.firstsurface + node.numsurfaces {
                let Some(surf) = model.surfaces.get(surf_idx) else { continue };
                if hooks.cull_surface(surf_idx, surf, clipflags) {
                    stats.culled_surfaces += 1;
                    continue;
                }
                let (flags, tex_idx) = (surf.flags, surf.texture_index());
                let cref = ChainRef::new(ctx.model_index, surf_idx);
                if flags & SURF_DRAWSKY != 0 && !ctx.sky_sphere {
                    chains.push_sky(cref);
                    stats.sky_chained += 1;
                } else {
                    let mut added = false;
                    if let (Some(state), Some(e)) = (vbo.as_mut(), add_env) {
                        added = add_surf_to_vbo(state, model, surf_idx, e)?;
                    }
                    if added {
                        stats.vbo_added += 1;
                    } else {
                        chains.push_texture(tex_idx.unwrap_or(0), cref);
                        stats.texture_chained += 1;
                    }
                }
            }
            recursive_inner(
                model,
                chains,
                hooks,
                node.children[1 - side],
                ctx,
                clipflags,
                vbo.as_mut().map(|b| &mut **b),
                add_env,
                stats,
                depth + 1,
            )
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TopViewCtx {
    pub frustum: [Plane; 6],
    pub clip_flags: u32,
    pub framecount: i32,
    pub visframecount: i32,
    pub ortho: OrthoBounds,
    pub model_index: usize,
}

/// `R_DrawWorldTopView`: do-while ход по дереву с ortho-куллом и дедупом
/// поверхностей по visframe. VBO здесь не используется (как в C).
pub fn draw_world_top_view(
    model: &mut Model,
    chains: &mut SurfaceChains,
    hooks: &mut dyn SurfaceHooks,
    node: NodeRef,
    ctx: &TopViewCtx,
    stats: &mut WorldWalkStats,
) -> RsurfResult<()> {
    topview_inner(model, chains, hooks, node, ctx, ctx.clip_flags, stats, 0)
}

fn topview_inner(
    model: &mut Model,
    chains: &mut SurfaceChains,
    hooks: &mut dyn SurfaceHooks,
    node_ref: NodeRef,
    ctx: &TopViewCtx,
    clipflags_in: u32,
    stats: &mut WorldWalkStats,
    depth: usize,
) -> RsurfResult<()> {
    if depth > 10_000 {
        return Err(RsurfError::DepthLimit);
    }
    let mut clipflags = clipflags_in;
    let mut current = Some(node_ref);
    while let Some(cur) = current.take() {
        match cur {
            NodeRef::Leaf(leaf_idx) => {
                let leaf = model
                    .leafs
                    .get(leaf_idx)
                    .ok_or(RsurfError::LeafOutOfRange(leaf_idx))?
                    .clone();
                if leaf.contents == CONTENTS_SOLID || leaf.visframe != ctx.visframecount {
                    return Ok(());
                }
                match clip_node_flags(&leaf.minmaxs, &ctx.frustum, clipflags) {
                    Some(f) => clipflags = f,
                    None => return Ok(()),
                }
                if cull_node_top_view(&leaf.minmaxs, &ctx.ortho) {
                    return Ok(());
                }
                for &si in &leaf.marksurfaces {
                    let Some(surf) = model.surfaces.get(si) else { continue };
                    if surf.visframe == ctx.framecount {
                        continue;
                    }
                    let (flags, tex_idx) = (surf.flags, surf.texture_index());
                    model.surfaces[si].visframe = ctx.framecount;
                    if hooks.cull_surface(si, &model.surfaces[si], clipflags) {
                        stats.culled_surfaces += 1;
                        continue;
                    }
                    if flags & SURF_DRAWSKY == 0 {
                        chains.push_texture(tex_idx.unwrap_or(0), ChainRef::new(ctx.model_index, si));
                        stats.texture_chained += 1;
                    }
                }
                if leaf.has_efrags {
                    hooks.store_efrags(leaf_idx);
                    stats.efrag_leafs += 1;
                }
                stats.leafs += 1;
                return Ok(());
            }
            NodeRef::Node(node_idx) => {
                let node = model
                    .nodes
                    .get(node_idx)
                    .ok_or(RsurfError::NodeOutOfRange(node_idx))?
                    .clone();
                if node.contents == CONTENTS_SOLID || node.visframe != ctx.visframecount {
                    return Ok(());
                }
                match clip_node_flags(&node.minmaxs, &ctx.frustum, clipflags) {
                    Some(f) => clipflags = f,
                    None => return Ok(()),
                }
                if cull_node_top_view(&node.minmaxs, &ctx.ortho) {
                    return Ok(());
                }
                for surf_idx in node.firstsurface..node.firstsurface + node.numsurfaces {
                    let Some(surf) = model.surfaces.get(surf_idx) else { continue };
                    if surf.visframe == ctx.framecount {
                        continue;
                    }
                    let (flags, tex_idx) = (surf.flags, surf.texture_index());
                    model.surfaces[surf_idx].visframe = ctx.framecount;
                    if hooks.cull_surface(surf_idx, &model.surfaces[surf_idx], clipflags) {
                        stats.culled_surfaces += 1;
                        continue;
                    }
                    if flags & SURF_DRAWSKY == 0 {
                        chains.push_texture(tex_idx.unwrap_or(0), ChainRef::new(ctx.model_index, surf_idx));
                        stats.texture_chained += 1;
                    }
                }
                topview_inner(model, chains, hooks, node.children[0], ctx, clipflags, stats, depth + 1)?;
                current = Some(node.children[1]);
            }
        }
    }
    Ok(())
}

/// `R_DrawWorld` (подготовка): сброс lightmap/fullbright/detail головок и
/// обход мира (обычный или top-view). GL-проходы — отдельными функциями.
pub fn draw_world_walk(
    model: &mut Model,
    chains: &mut SurfaceChains,
    hooks: &mut dyn SurfaceHooks,
    walk: &WorldWalkCtx,
    ortho: Option<&TopViewCtx>,
    root: NodeRef,
    vbo: Option<&mut VboState>,
    add_env: Option<&AddSurfEnv>,
    stats: &mut WorldWalkStats,
) -> RsurfResult<()> {
    chains.clear_lightmaps();
    match ortho {
        Some(top) => draw_world_top_view(model, chains, hooks, root, top, stats),
        None => recursive_world_node(model, chains, hooks, root, walk, vbo, add_env, stats),
    }
}

// ============================ R_DrawStaticModel / R_DrawStaticBrushes ============================

/// `R_DrawStaticModel`: box-cull вынесен в параметр (R_CullBox — чужая подсистема),
/// mark-lights — hook, поверхности — sky/VBO/texture цепочки.
pub fn draw_static_model(
    model: &mut Model,
    model_idx: usize,
    chains: &mut SurfaceChains,
    hooks: &mut dyn SurfaceHooks,
    clipflags: u32,
    sky_sphere: bool,
    box_culled: bool,
    lights: &[DLight],
    time: f32,
    vbo: Option<&mut VboState>,
    add_env: Option<&AddSurfEnv>,
    stats: &mut WorldWalkStats,
) -> RsurfResult<()> {
    if box_culled {
        return Ok(());
    }
    for (k, l) in lights.iter().enumerate() {
        if l.die < time || l.radius == 0.0 {
            continue;
        }
        hooks.mark_lights(k, 1u32 << k);
    }
    let start = model.firstmodelsurface;
    let end = (start + model.nummodelsurfaces).min(model.surfaces.len());
    let mut vbo = vbo;
    for surf_idx in start..end {
        let surf = &model.surfaces[surf_idx];
        if hooks.cull_surface(surf_idx, surf, clipflags) {
            stats.culled_surfaces += 1;
            continue;
        }
        let (flags, tex_idx) = (surf.flags, surf.texture_index());
        let cref = ChainRef::new(model_idx, surf_idx);
        if flags & SURF_DRAWSKY != 0 && !sky_sphere {
            chains.push_sky(cref);
            stats.sky_chained += 1;
            continue;
        }
        let mut added = false;
        if let (Some(state), Some(e)) = (vbo.as_mut(), add_env) {
            added = add_surf_to_vbo(state, model, surf_idx, e)?;
        }
        if added {
            stats.vbo_added += 1;
        } else {
            chains.push_texture(tex_idx.unwrap_or(0), cref);
            stats.texture_chained += 1;
        }
    }
    Ok(())
}

/// `R_DrawStaticBrushes` для подготовленного среза моделей (список статических
/// сущностей и их моделей — на вызывающем; см. NEEDS).
pub fn draw_static_brushes(
    models: &mut [Model],
    chains: &mut SurfaceChains,
    hooks: &mut dyn SurfaceHooks,
    clipflags: u32,
    sky_sphere: bool,
    lights: &[DLight],
    time: f32,
    mut vbo: Option<&mut VboState>,
    add_env: Option<&AddSurfEnv>,
    stats: &mut WorldWalkStats,
) -> RsurfResult<()> {
    for mi in 0..models.len() {
        let (model, rest) = models.split_at_mut(mi + 1);
        let model = &mut model[mi];
        let _ = rest;
        draw_static_model(
            model,
            mi,
            chains,
            hooks,
            clipflags,
            sky_sphere,
            false,
            lights,
            time,
            vbo.as_mut().map(|b| &mut **b),
            add_env,
            stats,
        )?;
    }
    Ok(())
}

// ============================ R_MarkLeaves / PVS ============================

#[derive(Debug, Clone, PartialEq)]
pub enum MarkLeavesOutcome {
    SkippedNoDraw,
    SkippedUnchanged,
    SkippedLockPvs,
    MarkedAll,
    MarkedPvs { combined_len: usize },
}

#[derive(Debug, Clone)]
pub struct MarkLeavesParams<'a> {
    pub draw_world: bool,
    pub novis_modified: bool,
    pub reset_vis: bool,
    pub viewleaf_unchanged: bool,
    pub lockpvs: bool,
    pub novis: bool,
    pub draw_ortho: bool,
    pub has_viewleaf: bool,
    pub has_visdata: bool,
    pub leaves_differ: bool,
    pub pvs: &'a [u8],
    pub pvs2: &'a [u8],
}
impl<'a> Default for MarkLeavesParams<'a> {
    fn default() -> Self {
        Self {
            draw_world: true,
            novis_modified: false,
            reset_vis: false,
            viewleaf_unchanged: false,
            lockpvs: false,
            novis: false,
            draw_ortho: false,
            has_viewleaf: true,
            has_visdata: true,
            leaves_differ: false,
            pvs: &[],
            pvs2: &[],
        }
    }
}

pub fn vis_bit(vis: &[u8], leaf: usize) -> bool {
    match vis.get(leaf >> 3) {
        Some(b) => b & (1u8 << (leaf & 7)) != 0,
        None => false,
    }
}
/// Объединение PVS двух листьев: `longs=(numleafs+31)>>5`, OR по 4 байта.
pub fn combine_vis(a: &[u8], b: &[u8], numleafs: usize) -> Vec<u8> {
    let longs = (numleafs + 31) >> 5;
    let bytes = longs << 2;
    let mut out = vec![0u8; bytes];
    for i in 0..bytes {
        out[i] = a.get(i).copied().unwrap_or(0) | b.get(i).copied().unwrap_or(0);
    }
    out
}

/// `R_MarkLeaves`: ранние выходы, mark-all при novis/ortho/нет viewleaf/visdata,
/// иначе PVS с подъёмом по parent-цепочке до корня. Конвенция: `leafs[0]` — solid.
pub fn apply_mark_leaves(
    model: &mut Model,
    params: &MarkLeavesParams,
    visframecount: &mut i32,
) -> MarkLeavesOutcome {
    if !params.draw_world {
        return MarkLeavesOutcome::SkippedNoDraw;
    }
    let reset = params.novis_modified || params.reset_vis;
    let has_viewleaf = params.has_viewleaf && !reset;
    let unchanged = params.viewleaf_unchanged && !reset;
    if unchanged && !params.novis && has_viewleaf {
        return MarkLeavesOutcome::SkippedUnchanged;
    }
    if params.lockpvs {
        return MarkLeavesOutcome::SkippedLockPvs;
    }
    *visframecount += 1;
    let vc = *visframecount;
    if params.novis || params.draw_ortho || !has_viewleaf || !params.has_visdata {
        for leaf in model.leafs.iter_mut().skip(1) {
            leaf.visframe = vc;
        }
        for node in model.nodes.iter_mut() {
            node.visframe = vc;
        }
        return MarkLeavesOutcome::MarkedAll;
    }
    let combined: Vec<u8> = if params.leaves_differ {
        let numleafs = model.leafs.len().saturating_sub(1);
        combine_vis(params.pvs, params.pvs2, numleafs)
    } else {
        params.pvs.to_vec()
    };
    let numleafs = model.leafs.len().saturating_sub(1);
    for i in 0..numleafs {
        if !vis_bit(&combined, i) {
            continue;
        }
        let leaf_idx = i + 1;
        let mut cur = match model.leafs.get(leaf_idx) {
            Some(l) => l.parent,
            None => None,
        };
        while let Some(ni) = cur {
            let Some(node) = model.nodes.get_mut(ni) else { break };
            if node.visframe == vc {
                break;
            }
            node.visframe = vc;
            cur = node.parent;
        }
    }
    MarkLeavesOutcome::MarkedPvs {
        combined_len: combined.len(),
    }
}

// ============================ R_DrawTriangleOutlines / R_DrawVBO ============================

/// Собирает (surf, poly) из lightmap- и dynamic-цепочек для wireframe-прохода.
pub fn collect_triangle_outlines(
    models: &[Model],
    chains: &SurfaceChains,
) -> Vec<(ChainRef, usize)> {
    let mut out = Vec::new();
    let push = |cref: ChainRef, out: &mut Vec<(ChainRef, usize)>| {
        if let Some(model) = models.get(cref.model) {
            if let Some(surf) = model.surfaces.get(cref.surf) {
                for pi in 0..surf.polys.len() {
                    out.push((cref, pi));
                }
            }
        }
    };
    for head in &chains.lightmap_heads {
        for &cref in head {
            push(cref, &mut out);
        }
    }
    for &cref in &chains.dynamic {
        push(cref, &mut out);
    }
    out
}

/// `R_DrawTriangleOutlines` через трейт.
pub fn draw_triangle_outlines<G: GlBackend>(
    gl: &mut G,
    models: &[Model],
    chains: &SurfaceChains,
    wireframe: bool,
) -> usize {
    if !wireframe {
        return 0;
    }
    gl.disable("GL_TEXTURE_2D");
    gl.disable("GL_DEPTH_TEST");
    gl.color4f(1.0, 1.0, 1.0, 1.0);
    gl.polygon_mode("GL_LINE");
    let items = collect_triangle_outlines(models, chains);
    for (cref, pi) in &items {
        let Some(model) = models.get(cref.model) else { continue };
        let Some(surf) = model.surfaces.get(cref.surf) else { continue };
        let Some(poly) = surf.polys.get(*pi) else { continue };
        gl.begin_polygon();
        for v in &poly.verts {
            gl.vertex3fv([v[0], v[1], v[2]]);
        }
        gl.end_polygon();
    }
    gl.polygon_mode("GL_FILL");
    gl.enable("GL_DEPTH_TEST");
    gl.enable("GL_TEXTURE_2D");
    items.len()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawVboEnv {
    pub r_vbo_enabled: bool,
    pub draw_lightmap: bool,
    pub draw_textures: bool,
    pub numlightmaps: usize,
}

/// `R_DrawVBO` (упрощённо PASS 1): обход lightmap/texture диапазонов,
/// draw_elements по накопленным индексам, сброс curindex/dlightchain и
/// frame-лимитов. Bump/detail/decal проходы и pointer-setup — в NEEDS.
pub fn draw_vbo<G: GlBackend>(
    gl: &mut G,
    state: &mut VboState,
    model: &Model,
    texs: &LightmapTextures,
    env: &DrawVboEnv,
) -> usize {
    if !env.r_vbo_enabled || state.arrays.is_empty() {
        return 0;
    }
    let numtextures = model.textures.len();
    if state.minlightmap > state.minarraysplit_lm {
        state.minlightmap = state.minarraysplit_lm;
    }
    if state.maxlightmap < state.maxarraysplit_lm {
        state.maxlightmap = state.maxarraysplit_lm;
    }
    if state.maxlightmap > env.numlightmaps as i32 {
        state.maxlightmap = env.numlightmaps as i32;
    }
    if state.mintexture > state.minarraysplit_tex {
        state.mintexture = state.minarraysplit_tex;
    }
    if state.maxtexture < state.maxarraysplit_tex {
        state.maxtexture = state.maxarraysplit_tex;
    }
    if state.maxtexture > numtextures as i32 {
        state.maxtexture = numtextures as i32;
    }
    gl.bind_buffer(state.arrays[0].glindex);
    let (k_min, k_max) = (state.minlightmap.max(0) as usize, state.maxlightmap.max(0) as usize);
    let (j_min, j_max) = (state.mintexture.max(0) as usize, state.maxtexture.max(0) as usize);
    let mut drawn = 0usize;
    for k in k_min..k_max {
        if env.draw_lightmap && k < texs.textures.len() {
            gl.bind_texture(XASH_TEXTURE1, texs.textures[k]);
        }
        for j in j_min..j_max {
            let base = k * numtextures + j;
            if base >= state.textures.len() {
                continue;
            }
            if state.textures[base].vboarray.is_none() {
                continue;
            }
            let mut node = Some(base);
            while let Some(ni) = node {
                let (curindex, has_dlight, next) = {
                    let t = &state.textures[ni];
                    (t.curindex, !t.dlightchain.is_empty(), t.next)
                };
                if curindex > 0 || has_dlight {
                    if env.draw_textures {
                        if let Some(Some(t)) = model.textures.get(j) {
                            gl.bind_texture(XASH_TEXTURE0, t.gl_texturenum);
                        }
                    }
                    let indices: Vec<u16> = state.textures[ni].indexarray[..curindex.min(state.textures[ni].indexarray.len())].to_vec();
                    gl.draw_elements(&indices);
                    drawn += 1;
                }
                state.textures[ni].curindex = 0;
                state.textures[ni].dlightchain.clear();
                node = next;
            }
        }
        if k < state.decals.lm_heads.len() {
            state.decals.lm_heads[k].clear();
        }
    }
    state.reset_frame_limits();
    gl.bind_buffer(0);
    drawn
}

// ============================ тесты ============================

#[cfg(test)]
mod tests {
    use super::*;

    fn identity_gamma() -> [u8; 256] {
        let mut t = [0u8; 256];
        for i in 0..256 {
            t[i] = i as u8;
        }
        t
    }

    fn square_model(flags: u32, extra_mid: bool) -> Model {
        let mut vertexes = vec![[0.0, 0.0, 0.0]];
        if extra_mid {
            vertexes.push([32.0, 0.0, 0.0]);
        }
        vertexes.push([64.0, 0.0, 0.0]);
        vertexes.push([64.0, 64.0, 0.0]);
        vertexes.push([0.0, 64.0, 0.0]);
        let n = vertexes.len();
        let mut edges = vec![EdgeDef { v: [0, 0] }];
        let mut surfedges = Vec::new();
        for i in 0..n {
            edges.push(EdgeDef {
                v: [i as u16, ((i + 1) % n) as u16],
            });
            surfedges.push((i + 1) as i32);
        }
        let mut surf = Surface::default();
        surf.flags = flags;
        surf.numedges = n as i32;
        surf.texinfo.texture = Some(0);
        surf.styles = [0, LS_NONE, LS_NONE, LS_NONE];
        Model {
            name: "test.bsp".into(),
            is_brush: true,
            textures: vec![Some(TextureDef::new("grass", 64, 64, 7))],
            vertexes,
            edges,
            surfedges,
            surfaces: vec![surf],
            has_lightdata: true,
            ..Default::default()
        }
    }

    #[test]
    fn allocator_last_valid_spot_quirk() {
        let mut st = LightmapState::new();
        // C `LM_AllocBlock`: окно i=0 валидно (best=16); окна 1..15 ломаются
        // на j=0 (16>=best); окно i=16 целиком нулевое -> best2=0, best=0,
        // best_x=16, дальше col>=0 ломает все окна. Итог — рядом, не стопкой.
        assert_eq!(st.alloc_block(16, 16, 128), Some((0, 0)));
        assert_eq!(st.allocated[0], 16);
        assert_eq!(st.alloc_block(16, 16, 128), Some((16, 0)));
        assert_eq!(st.allocated[0], 16);
        assert_eq!(st.allocated[16], 16);
        assert_eq!(st.block_height(128), 16);
        assert_eq!(st.alloc_block(16, 129, 128), None);
        assert_eq!(st.alloc_block(128, 1, 128), None);
        st.init_block();
        assert_eq!(st.block_height(128), 0);
    }

    #[test]
    fn bound_poly_defaults() {
        let (mins, maxs) = bound_poly(&[]);
        assert_eq!(mins, [99999.0; 3]);
        assert_eq!(maxs, [-99999.0; 3]);
        let (mins, maxs) = bound_poly(&[[1.0, -2.0, 3.0], [-4.0, 5.0, 0.0]]);
        assert_eq!(mins, [-4.0, -2.0, 0.0]);
        assert_eq!(maxs, [1.0, 5.0, 3.0]);
    }

    #[test]
    fn build_polygon_and_colinear_elimination() {
        let ctx = SubdivideCtx::default();
        let model = square_model(0, true);
        let out = gl_build_polygon_from_surface(&model, 0, false, &ctx).unwrap();
        assert_eq!(out.n_colin_elim, 1);
        let poly = out.poly.unwrap();
        assert_eq!(poly.numverts(), 4);
        assert_eq!(&poly.verts[0][0..3], &[0.0, 0.0, 0.0]);
        let kept = gl_build_polygon_from_surface(&model, 0, true, &ctx).unwrap();
        assert_eq!(kept.poly.unwrap().numverts(), 5);
        let uw = square_model(SURF_UNDERWATER, true);
        let out3 = gl_build_polygon_from_surface(&uw, 0, false, &ctx).unwrap();
        assert_eq!(out3.poly.unwrap().numverts(), 5);
    }

    #[test]
    fn tex_coords_formula() {
        let mut surf = Surface::default();
        surf.texturemins = [-16, 32];
        surf.light_s = 10;
        surf.light_t = 20;
        // s0 = 64+8=72 (vec0 x=1 off 8); t0 = 32+4=36
        surf.texinfo.vecs = [[1.0, 0.0, 0.0, 8.0], [0.0, 1.0, 0.0, 4.0]];
        let ctx = SubdivideCtx { block_size: 128, lm_sample_size: 16 };
        let (s, t, ls, lt) = surface_tex_coords(&[64.0, 32.0, 0.0], &surf, 64.0, 64.0, &ctx);
        assert!((s - 72.0 / 64.0).abs() < 1e-6);
        assert!((t - 36.0 / 64.0).abs() < 1e-6);
        assert!((ls - (72.0 + 16.0 + 160.0 + 8.0) / 2048.0).abs() < 1e-6);
        assert!((lt - (36.0 - 32.0 + 320.0 + 8.0) / 2048.0).abs() < 1e-6);
    }

    #[test]
    fn subdivide_large_square() {
        let mut model = square_model(0, false);
        model.vertexes = vec![
            [0.0, 0.0, 0.0],
            [128.0, 0.0, 0.0],
            [128.0, 128.0, 0.0],
            [0.0, 128.0, 0.0],
        ];
        model.textures[0] = Some(TextureDef::new("sky", 128, 128, 3));
        let ctx = SubdivideCtx::default();
        let polys = gl_subdivide_surface(&model, 0, &ctx).unwrap();
        assert_eq!(polys.len(), 4);
        for p in &polys {
            assert_eq!(p.numverts(), 6);
            assert_eq!(p.verts[1], *p.verts.last().unwrap());
        }
        let many = vec![[0.0f32; 3]; 61];
        let surf = Surface::default();
        let mut out = Vec::new();
        assert_eq!(
            subdivide_polygon_r(&surf, None, &many, &ctx, &mut out),
            Err(RsurfError::TooManyVerts(61))
        );
    }

    #[test]
    fn texture_animation_walks() {
        let mut t0 = TextureDef::new("a0", 16, 16, 1);
        t0.anim_total = -2;
        t0.anim_min = 0;
        t0.anim_max = 1;
        t0.anim_next = Some(1);
        let mut t1 = TextureDef::new("a1", 16, 16, 2);
        t1.anim_min = 1;
        t1.anim_max = 2;
        t1.anim_next = Some(0);
        let textures = vec![Some(t0), Some(t1)];
        assert_eq!(texture_random_tiling(&textures, 0, 1).unwrap(), 1);
        assert_eq!(texture_random_tiling(&textures, 0, 4).unwrap(), 0);
        assert_eq!(texture_random_tiling(&textures, 0, -3).unwrap(), 1);
        assert_eq!(texture_animation(&textures, 0, 2, &TextureAnimCtx::default()).unwrap(), 0);

        let mut t2 = TextureDef::new("b0", 16, 16, 3);
        t2.anim_total = 2;
        t2.anim_min = 0;
        t2.anim_max = 1;
        t2.anim_next = Some(3);
        t2.alternate_anims = Some(3);
        let mut t3 = TextureDef::new("b1", 16, 16, 4);
        // Лоадер (model.c) ставит anim_total каждому кадру цепочки, не только
        // голове; без него C `R_TextureAnim` после alternate-подстановки
        // упирался бы в `if (!base->anim_total) return base`.
        t3.anim_total = 2;
        t3.anim_min = 1;
        t3.anim_max = 2;
        t3.anim_next = Some(2);
        let textures2 = vec![None, None, Some(t2), Some(t3)];
        let ctx0 = TextureAnimCtx::default();
        assert_eq!(texture_anim(&textures2, 2, &ctx0).unwrap(), 2);
        let ctx1 = TextureAnimCtx { time: 0.05, ..Default::default() };
        assert_eq!(texture_anim(&textures2, 2, &ctx1).unwrap(), 3);
        let ctx_alt = TextureAnimCtx { time: 0.0, current_frame: 1, ..Default::default() };
        assert_eq!(texture_anim(&textures2, 2, &ctx_alt).unwrap(), 2);

        let mut broken = TextureDef::new("x", 16, 16, 5);
        broken.anim_total = 1;
        broken.anim_min = 5;
        broken.anim_max = 6;
        let bt = vec![Some(broken)];
        assert_eq!(texture_anim(&bt, 0, &ctx0), Err(RsurfError::TextureAnimBroken));
        let mut inf = TextureDef::new("y", 16, 16, 6);
        inf.anim_total = 1;
        inf.anim_min = 5;
        inf.anim_max = 6;
        inf.anim_next = Some(0);
        let it = vec![Some(inf)];
        assert_eq!(texture_anim(&it, 0, &ctx0), Err(RsurfError::TextureAnimInfinite));
    }

    #[test]
    fn build_lightmap_two_styles() {
        let gamma = identity_gamma();
        let lv = [128i32, 64];
        let env = LightmapBuildEnv { lm_sample_size: 16, lightstylevalue: &lv, tex_gamma: &gamma };
        let mut surf = Surface::default();
        surf.extents = [16, 16];
        surf.styles = [0, 1, LS_NONE, LS_NONE];
        let samples = vec![
            Color24::new(128, 64, 32),
            Color24::new(0, 0, 0),
            Color24::new(0, 0, 0),
            Color24::new(0, 0, 0),
            Color24::new(128, 128, 128),
            Color24::new(0, 0, 0),
            Color24::new(0, 0, 0),
            Color24::new(0, 0, 0),
        ];
        let mut dest = vec![0u8; 16];
        build_lightmap_into(&surf, &samples, &env, &mut dest, 8, None).unwrap();
        // (128*128 + 128*64) >> 7 = 192 ; (64*128 + 128*64)>>7 = 128 ; (32*128+128*64)>>7=96
        assert_eq!(&dest[0..4], &[192, 128, 96, 255]);
        assert_eq!(&dest[4..8], &[0, 0, 0, 255]);
    }

    #[test]
    fn dynamic_lights_axial_plane() {
        let gamma = identity_gamma();
        let mut surf = Surface::default();
        surf.extents = [16, 16];
        surf.plane = Plane::new([1.0, 0.0, 0.0], 0.0, 0);
        surf.dlightbits = 1;
        let mut bl = vec![[0u32; 3]; 4];
        let dl = DLight {
            origin: [0.0, 8.0, 8.0],
            radius: 32.0,
            minlight: 0.0,
            color: Color24::new(128, 0, 0),
            die: 0.0,
        };
        let call = DynLightCall {
            lights: &[dl],
            local_origins: &[[0.0, 8.0, 8.0]],
        };
        add_dynamic_lights(&mut bl, &surf, 16, &call, &gamma);
        assert_eq!(bl[0][0], 3072);
        assert_eq!(bl[1][0], 1536);
        assert_eq!(bl[2][0], 3072);
        assert_eq!(bl[3][0], 1536);
        // свет далеко от плоскости: rad обрезается дистанцией
        let mut bl2 = vec![[0u32; 3]; 4];
        let call2 = DynLightCall {
            lights: &[dl],
            local_origins: &[[20.0, 8.0, 8.0]],
        };
        add_dynamic_lights(&mut bl2, &surf, 16, &call2, &gamma);
        assert_eq!(bl2[0][0], 512);
    }

    #[test]
    fn deluxe_build_and_parse() {
        let gamma = identity_gamma();
        let lv = [1i32];
        let env = LightmapBuildEnv { lm_sample_size: 16, lightstylevalue: &lv, tex_gamma: &gamma };
        let mut surf = Surface::default();
        surf.styles = [0, LS_NONE, LS_NONE, LS_NONE];
        let samples = vec![Color24::new(255, 0, 0)];
        let deluxe = vec![Color24::new(255, 128, 128)];
        let mut dest = vec![0u8; 4];
        build_deluxe_into(&surf, &samples, &deluxe, &env, &mut dest, 4).unwrap();
        assert_eq!(dest, vec![255, 128, 128, 255]);

        let mut bytes = b"QLIT".to_vec();
        bytes.extend_from_slice(&1i32.to_le_bytes());
        bytes.extend_from_slice(&[1, 2, 3, 4, 5, 6]);
        let parsed = parse_deluxe_map(&bytes).unwrap();
        assert_eq!(parsed, vec![Color24::new(1, 2, 3), Color24::new(4, 5, 6)]);
        assert!(matches!(parse_deluxe_map(b"XXXX\x01\x00\x00\x00"), Err(RsurfError::InvalidDeluxe(_))));
        assert_eq!(deluxe_filename("maps/c1.bsp"), "maps/c1.dlit");
        assert_eq!(deluxe_filename("level"), "level.dlit");
    }

    #[test]
    fn chains_push_walk_take_and_plans() {
        let mut chains = SurfaceChains::new(2, 2);
        chains.push_texture(0, ChainRef::new(0, 1));
        chains.push_texture(0, ChainRef::new(0, 2));
        assert_eq!(chains.walk_texture(0), vec![ChainRef::new(0, 2), ChainRef::new(0, 1)]);
        assert_eq!(chains.take_texture(0).len(), 2);
        assert!(chains.walk_texture(0).is_empty());

        let mut model = square_model(SURF_DRAWTURB, false);
        let mut s2 = Surface::default();
        s2.texinfo.texture = Some(1);
        model.surfaces.push(s2);
        model.textures.push(Some(TextureDef::new("b", 16, 16, 9)));
        let mut chains2 = SurfaceChains::new(2, 1);
        chains2.push_texture(0, ChainRef::new(0, 0));
        chains2.push_texture(1, ChainRef::new(0, 1));
        let plans = plan_texture_chains(&model, &chains2, -1, false, 0.5);
        assert_eq!(plans.len(), 2);
        assert_eq!(plans[0].action, ChainPlanAction::SkipTranslucentWater);
        assert!(!plans[0].clears_chain);
        assert_eq!(plans[1].action, ChainPlanAction::RenderAll);
        assert!(plan_water_chains(&model, &chains2, 1.0).is_empty());
        let water = plan_water_chains(&model, &chains2, 0.5);
        assert_eq!(water.len(), 1);
        assert_eq!(water[0].tex_idx, 0);
    }

    #[test]
    fn create_surface_lightmap_and_upload() {
        let gamma = identity_gamma();
        let lv = [128i32];
        let build_env = LightmapBuildEnv { lm_sample_size: 16, lightstylevalue: &lv, tex_gamma: &gamma };
        let upload_env = UploadEnv::default();
        let mut st = LightmapState::new();
        let mut texs = LightmapTextures::default();
        let mut gl = RecordingGl::new();
        let mut surf = Surface::default();
        surf.extents = [16, 16];
        surf.styles = [0, LS_NONE, LS_NONE, LS_NONE];
        let samples = vec![Color24::new(10, 20, 30); 4];
        let ok = gl_create_surface_lightmap(&mut gl, &mut st, &mut texs, &mut surf, &samples, None, true, &upload_env, &build_env).unwrap();
        assert!(ok);
        assert_eq!((surf.light_s, surf.light_t), (0, 0));
        assert_eq!(surf.lightmaptexturenum, 0);
        assert_eq!(surf.cached_light[0], 128);
        assert_eq!(&st.lightmap_buffer[0..4], &[10, 20, 30, 255]);
        let tex = lm_upload_block(&mut gl, &mut st, &mut texs, false, &upload_env).unwrap();
        assert_eq!(tex, 1000);
        assert_eq!(texs.textures[0], 1000);
        assert_eq!(st.current_lightmap_texture, 1);
        assert!(gl.calls.iter().any(|c| matches!(c, GlCall::LoadTextureInternal { name, .. } if name == "*lightmap0")));
        st.current_lightmap_texture = 255;
        assert!(lm_upload_block(&mut gl, &mut st, &mut texs, false, &upload_env).is_err());
    }

    #[test]
    fn recursive_world_walk_order() {
        let mut model = Model::default();
        model.is_brush = true;
        for _ in 0..4 {
            model.surfaces.push(Surface::default());
        }
        model.surfaces[0].flags = SURF_DRAWSKY;
        model.surfaces[0].texinfo.texture = Some(0);
        model.surfaces[1].texinfo.texture = Some(1);
        model.surfaces[3].texinfo.texture = Some(1);
        model.textures = vec![Some(TextureDef::default()), Some(TextureDef::default())];
        let leaf = |contents: i32, marks: Vec<usize>| BspLeaf {
            contents,
            visframe: 7,
            marksurfaces: marks,
            ..Default::default()
        };
        model.leafs = vec![
            BspLeaf { contents: CONTENTS_SOLID, ..Default::default() },
            leaf(-1, vec![1]),
            leaf(-1, vec![2]),
        ];
        let mut root = BspNode::default();
        root.visframe = 7;
        root.plane = Plane::new([1.0, 0.0, 0.0], 0.0, 0);
        root.children = [NodeRef::Node(1), NodeRef::Leaf(1)];
        root.firstsurface = 0;
        root.numsurfaces = 2;
        let mut child = BspNode::default();
        child.visframe = 7;
        child.plane = Plane::new([1.0, 0.0, 0.0], 0.0, 0);
        child.children = [NodeRef::Leaf(2), NodeRef::Leaf(1)];
        child.firstsurface = 3;
        child.numsurfaces = 1;
        model.nodes = vec![root, child];

        let ctx = WorldWalkCtx {
            modelorg: [10.0, 0.0, 0.0],
            framecount: 9,
            visframecount: 7,
            ..Default::default()
        };
        let mut chains = SurfaceChains::new(2, 1);
        let mut hooks = NullHooks::default();
        let mut stats = WorldWalkStats::default();
        recursive_world_node(&mut model, &mut chains, &mut hooks, NodeRef::Node(0), &ctx, None, None, &mut stats).unwrap();
        assert_eq!(stats.leafs, 3);
        assert_eq!(chains.walk_sky(), vec![ChainRef::new(0, 0)]);
        // Front-first: дочерний узел пушит surf3, затем корень — surf1.
        // C prepend-ит в texturechain, поэтому walk от головы: [1, 3].
        assert_eq!(chains.walk_texture(1), vec![ChainRef::new(0, 1), ChainRef::new(0, 3)]);
        assert_eq!(model.surfaces[2].visframe, 9);
    }

    #[test]
    fn topview_cull() {
        let ortho = OrthoBounds { center: [0.0, 0.0], half: [10.0, 10.0] };
        assert!(cull_node_top_view(&[90.0, -10.0, 0.0, 110.0, 10.0, 0.0], &ortho));
        assert!(!cull_node_top_view(&[-10.0, -10.0, 0.0, 10.0, 10.0, 0.0], &ortho));
        let mut o2 = OrthoBounds::default();
        o2.set(&[-10.0, -20.0], &[30.0, 20.0]);
        assert_eq!(o2.center, [10.0, 0.0]);
        assert_eq!(o2.half, [20.0, 20.0]);
    }

    #[test]
    fn mark_leaves_pvs_and_all() {
        let mut model = Model::default();
        model.leafs = vec![
            BspLeaf { contents: CONTENTS_SOLID, ..Default::default() },
            BspLeaf { contents: -1, parent: Some(1), ..Default::default() },
            BspLeaf { contents: -1, parent: Some(1), ..Default::default() },
        ];
        let mut child = BspNode::default();
        child.parent = Some(0);
        model.nodes = vec![BspNode::default(), child];
        let pvs = [0b01u8];
        let params = MarkLeavesParams { pvs: &pvs, ..Default::default() };
        let mut vc = 0i32;
        let out = apply_mark_leaves(&mut model, &params, &mut vc);
        assert_eq!(out, MarkLeavesOutcome::MarkedPvs { combined_len: 1 });
        assert_eq!(vc, 1);
        assert_eq!(model.nodes[1].visframe, 1);
        assert_eq!(model.nodes[0].visframe, 1);

        let params_all = MarkLeavesParams { novis: true, ..Default::default() };
        let out2 = apply_mark_leaves(&mut model, &params_all, &mut vc);
        assert_eq!(out2, MarkLeavesOutcome::MarkedAll);
        assert_eq!(model.leafs[2].visframe, vc);

        let params_same = MarkLeavesParams { viewleaf_unchanged: true, has_viewleaf: true, ..Default::default() };
        let before = vc;
        assert_eq!(apply_mark_leaves(&mut model, &params_same, &mut vc), MarkLeavesOutcome::SkippedUnchanged);
        assert_eq!(vc, before);

        let combined = combine_vis(&[0xFF, 0, 0, 0], &[0, 0x0F, 0, 0], 40);
        assert_eq!(combined.len(), 8);
        assert_eq!(combined[1], 0x0F);
    }

    #[test]
    fn vbo_generate_add_and_draw() {
        let mut model = square_model(0, false);
        let s1 = model.surfaces[0].clone();
        model.surfaces.push(s1);
        model.surfaces.push({ let mut s = Surface::default(); s.flags = SURF_DRAWSKY; s });
        // полигоны для первых двух поверхностей
        let ctx = SubdivideCtx::default();
        for i in 0..2 {
            let out = gl_build_polygon_from_surface(&model, i, true, &ctx).unwrap();
            model.surfaces[i].polys.push(out.poly.unwrap());
        }
        let env = GenerateVboEnv::default();
        let gen = generate_vbo(&model, 1, &env).unwrap();
        let mut state = gen.state;
        assert_eq!(state.arrays[0].array_len(), 8);
        assert_eq!(state.surfdata[0].startindex, 0);
        assert_eq!(state.surfdata[1].startindex, 4);
        assert_eq!(state.textures[0].len, 12);
        assert_eq!(state.textures[0].indexarray.len(), 12);
        assert!(generate_vbo(&model, 1, &GenerateVboEnv { support_vbo: false, ..Default::default() }).is_err());

        let lv = [0i32; 256];
        let add_env = AddSurfEnv {
            r_vbo_enabled: true,
            buildlightmap: false,
            fullbright_cvar: false,
            has_lightdata: true,
            framecount: 1,
            lightstylevalue: &lv,
        };
        assert!(add_surf_to_vbo(&mut state, &mut model, 0, &add_env).unwrap());
        assert!(add_surf_to_vbo(&mut state, &mut model, 1, &add_env).unwrap());
        assert_eq!(state.textures[0].curindex, 12);
        assert_eq!(&state.textures[0].indexarray[0..3], &[0, 1, 2]);
        assert_eq!(&state.textures[0].indexarray[3..6], &[0, 2, 3]);
        assert_eq!(&state.textures[0].indexarray[6..9], &[4, 5, 6]);

        // динамическая ветка: стиль изменился и кадр совпадает
        let mut state2 = generate_vbo(&model, 1, &env).unwrap().state;
        model.surfaces[0].styles[0] = 5;
        model.surfaces[0].cached_light[0] = 0;
        model.surfaces[0].dlightframe = 1;
        let mut lv2 = [0i32; 256];
        lv2[5] = 999;
        let add_dyn = AddSurfEnv { buildlightmap: true, framecount: 1, lightstylevalue: &lv2, ..add_env.clone() };
        assert!(add_surf_to_vbo(&mut state2, &mut model, 0, &add_dyn).unwrap());
        assert_eq!(state2.textures[0].curindex, 0);
        assert_eq!(state2.textures[0].dlightchain, vec![0]);

        let mut gl = RecordingGl::new();
        let texs = LightmapTextures::default();
        let drawn = draw_vbo(&mut gl, &mut state, &model, &texs, &DrawVboEnv {
            r_vbo_enabled: true,
            draw_lightmap: true,
            draw_textures: true,
            numlightmaps: 1,
        });
        assert_eq!(drawn, 1);
        assert_eq!(state.textures[0].curindex, 0);
        assert_eq!(state.minlightmap, MAX_LIGHTMAPS as i32);
        assert!(gl.calls.iter().any(|c| matches!(c, GlCall::DrawElements(v) if v.len() == 12)));
    }

    #[test]
    fn fog_and_has_lightmap() {
        let env = FogEnv { fog_enabled: true, fog_color: [0.25, 0.25, 0.25], ..Default::default() };
        let c = surface_fog_color(&env).unwrap();
        for v in c {
            assert!((v - 0.5).abs() < 1e-6);
        }
        let raw = surface_fog_color(&FogEnv { rendermode_trans_texture: true, ..env }).unwrap();
        assert_eq!(raw, [0.25; 3]);
        assert_eq!(surface_fog_color(&FogEnv { fog_enabled: false, fog_custom: false, ..env }), None);
        let mut gl = RecordingGl::new();
        assert!(!gl_setup_fog_color_for_surfaces(&mut gl, &FogEnv::default()));
        assert!(gl.calls.is_empty());

        assert!(r_has_lightmap(&HasLightmapEnv::default()));
        assert!(!r_has_lightmap(&HasLightmapEnv { rendermode: Some(K_RENDER_TRANS_ADD), ..Default::default() }));
        assert!(!r_has_lightmap(&HasLightmapEnv { effects: EF_FULLBRIGHT, rendermode: Some(0), ..Default::default() }));
        assert!(r_has_lightmap(&HasLightmapEnv { effects: EF_FULLBRIGHT, rendermode: None, ..Default::default() }));
    }

    #[test]
    fn conveyor_and_poly_chain_offsets() {
        let ctx = ConveyorCtx { rendercolor: [0, 1, 0], time: 2.0, src_width: 64.0 };
        let (so, to) = conveyor_offsets(&ctx);
        assert!((so - 0.5).abs() < 1e-4, "so={so}");
        assert!(to.abs() < 1e-4 || (to - 1.0).abs() < 1e-4 || to < 1e-3, "to={to}");

        let poly = GlPoly {
            flags: 0,
            verts: vec![[1.0, 2.0, 3.0, 0.1, 0.2, 0.5, 0.25]],
        };
        let mut gl = RecordingGl::new();
        let n = draw_gl_poly_chain(&mut gl, &[poly.clone()], 0.1, 0.05);
        assert_eq!(n, 1);
        assert!(gl.calls.iter().any(|c| matches!(c, GlCall::TexCoord2f(s, t) if (*s - 0.4).abs() < 1e-6 && (*t - 0.2).abs() < 1e-6)));
    }

    #[test]
    fn classify_brush_poly_branches() {
        let lv: Vec<i32> = (0..256).map(|i| if i == 5 { 20 } else if i == 40 { 20 } else { 10 }).collect();
        let base = BrushPolyEnv { lightstylevalue: &lv, framecount: 10, ..Default::default() };
        let mut surf = Surface::default();
        surf.styles = [5, LS_NONE, LS_NONE, LS_NONE];
        surf.cached_light[0] = 10;
        surf.dlightframe = 9;
        assert_eq!(classify_brush_poly(&surf, &base).lightmap, LightmapDisposition::DynamicChain);
        surf.styles[0] = 40;
        assert_eq!(classify_brush_poly(&surf, &base).lightmap, LightmapDisposition::RebuildInPlaceStaticChain);
        surf.styles[0] = 0;
        surf.cached_light[0] = 0;
        surf.dlightframe = 10; // текущий кадр: dynamic, не rebuild
        assert_eq!(classify_brush_poly(&surf, &base).lightmap, LightmapDisposition::DynamicChain);
        surf.dlightframe = 9;
        assert_eq!(classify_brush_poly(&surf, &base).lightmap, LightmapDisposition::RebuildInPlaceStaticChain);

        let mut water = Surface::default();
        water.flags = SURF_DRAWTURB;
        assert!(matches!(classify_brush_poly(&water, &base).action, BrushPolyAction::Water { .. }));
        let mut sky = Surface::default();
        sky.flags = SURF_DRAWSKY;
        assert_eq!(classify_brush_poly(&sky, &base).action, BrushPolyAction::SkySkip);
        let sphere = BrushPolyEnv { sky_sphere: true, ..BrushPolyEnv { lightstylevalue: &lv, ..Default::default() } };
        assert_eq!(classify_brush_poly(&sky, &sphere).action, BrushPolyAction::SkyEmitLayers);

        let mut tiled = Surface::default();
        tiled.flags = SURF_DRAWTILED;
        let env_fb = BrushPolyEnv { fb_texturenum: 9, dt_texturenum: 0, detail_textures_cvar: true, fog_active: true, gray_detail_texnum: 77, ..base.clone() };
        let plan = classify_brush_poly(&tiled, &env_fb);
        assert_eq!(plan.lightmap, LightmapDisposition::None);
        assert_eq!(plan.fullbright_tex, Some(9));
        assert_eq!(plan.detail_tex, Some(77));
        assert!(plan.detail_is_gray_stub);
    }

    #[test]
    fn blend_plan_flush_on_overflow() {
        let mut model = Model::default();
        for _ in 0..2 {
            let mut s = Surface::default();
            s.extents = [79 * 16, 79 * 16];
            model.surfaces.push(s);
        }
        let models = vec![model];
        let mut chains = SurfaceChains::new(1, 1);
        chains.push_lightmap(0, ChainRef::new(0, 0));
        chains.push_dynamic(ChainRef::new(0, 1));
        chains.push_dynamic(ChainRef::new(0, 0));
        // dynamic order (prepend): [surf0, surf1]
        let mut st = LightmapState::new();
        let plan = plan_blend_lightmaps(&models, &chains, &mut st, &BlendEnv { r_dynamic: true, block_size: 128, lm_sample_size: 16 }).unwrap();
        let kinds: Vec<&str> = plan.steps.iter().map(|s| match s {
            BlendStep::StaticPass { .. } => "static",
            BlendStep::Alloc { .. } => "alloc",
            BlendStep::Flush { .. } => "flush",
        }).collect();
        assert_eq!(kinds, vec!["static", "alloc", "flush", "alloc", "flush"]);
    }

    #[test]
    fn decal_vbo_decision_and_copy() {
        assert_eq!(decal_vbo_decision(8), DecalVboDecision::CopiedToVbo(8));
        assert_eq!(decal_vbo_decision(9), DecalVboDecision::UseClientArrays);
        let mut data = DecalData::new(1);
        let verts9 = vec![[0.0f32; 7]; 9];
        assert_eq!(add_decal_vbo(&mut data, 3, &verts9).unwrap(), DecalVboDecision::UseClientArrays);
        assert_eq!(data.numverts[3], -1);
        let verts2 = vec![[1.0, 2.0, 3.0, 0.25, 0.5, 0.75, 1.0]; 2];
        assert_eq!(add_decal_vbo(&mut data, 4, &verts2).unwrap(), DecalVboDecision::CopiedToVbo(2));
        assert_eq!(data.numverts[4], 2);
        assert_eq!(data.verts[4 * DECAL_VERTS_CUT].pos, [1.0, 2.0, 3.0]);
        assert_eq!(data.verts[4 * DECAL_VERTS_CUT].lm_tc, [0.75, 1.0]);
    }

    #[test]
    fn multitexture_state_transitions() {
        let mut st = MultiTexState { bump_enabled: true, details_enabled: true, ..Default::default() };
        st.disable_bump_state();
        assert_eq!((st.tmu_lm, st.tmu_gl, st.tmu_dt), (1, 0, 2));
        st.bump_enabled = true;
        st.enable_bump_state(4);
        assert_eq!((st.tmu_lm, st.tmu_gl, st.tmu_dt), (3, 2, -1));

        let mut st2 = MultiTexState { tmu_dt: 2, ..Default::default() };
        let input = SetupVboTextureInput {
            bump_cvar: true,
            skipbump_flag: false,
            deluxe_present: true,
            nm_texturenum: 5,
            detail_cvar: true,
            dt_texturenum: 7,
            gl_texturenum: 42,
            white_texturenum: 1,
            lightmap_only_cvar: false,
            detail_scale: (2.0, 3.0),
            max_texture_units: 4,
        };
        let out = setup_vbo_texture_state(&mut st2, &input);
        assert!(out.bump_enabled);
        assert!(out.bump_changed);
        // bump с max_units=4 ставит tmu_dt=-1 ДО проверки detail — detail не включается (как в C)
        assert!(!out.details_enabled);
        assert_eq!(out.bind_gl_texnum, 42);
    }

    #[test]
    fn build_lightmaps_integration() {
        let gamma = identity_gamma();
        let lv = [128i32];
        let mut model = square_model(0, false);
        model.lightdata = vec![Color24::new(200, 100, 50); 4];
        model.extras = vec![ExtraSurf::default()];
        let sub = { let mut m = square_model(0, false); m.is_submodel = true; m };
        let mut models = vec![model, sub];
        let env = BuildLightmapsEnv {
            block_size: 128,
            lm_sample_size: 16,
            lightstylevalue: &lv,
            tex_gamma: &gamma,
            large_lightmaps: false,
            dlight_texture: 0,
            dlight_texture2: 0,
            is_q1_bsp: false,
            keep_tjunctions: true,
            sky_sphere: false,
        };
        let mut st = LightmapState::new();
        let mut texs = LightmapTextures::default();
        let mut chains = SurfaceChains::new(1, 1);
        let mut gl = RecordingGl::new();
        let stats = gl_build_lightmaps(&mut gl, &mut st, &mut texs, &mut chains, &mut models, &env, &|| {}, None).unwrap();
        assert_eq!(stats.surfaces, 1);
        assert_eq!(stats.polys_built, 1);
        assert_eq!(models[0].surfaces[0].polys.len(), 1);
        assert_eq!(texs.textures[0], 1000);
        assert_eq!(st.current_lightmap_texture, 1);
    }

    #[test]
    fn surface_sort_far_to_near() {
        assert_eq!(surface_compare(10.0, 5.0), core::cmp::Ordering::Less);
        assert_eq!(surface_compare(5.0, 10.0), core::cmp::Ordering::Greater);
        let mut ids = vec![0usize, 1, 2];
        let lens = [1.0f32, 9.0, 5.0];
        sort_surfaces_far_to_near(&mut ids, |i| lens[i]);
        assert_eq!(ids, vec![1, 2, 0]);
    }

    #[test]
    fn gamma_table_identity_at_2() {
        let t = build_texture_gamma_table(2.0, 2.0);
        assert_eq!(t[0], 0);
        assert!((t[128] as i32 - 128).abs() <= 1);
        assert_eq!(t[255], 255);
    }

    #[test]
    fn noop_gl_is_neutral_and_never_panics() {
        // REALIZATION: NoopGl/TodoGl — нейтральные дефолты trait'а, не паники.
        let mut gl = NoopGl;
        gl.fog_color([1.0, 2.0, 3.0]);
        gl.bind_texture(0, 42);
        gl.select_texture(1);
        gl.tex_sub_image2d(0, 0, 4, 4, &[0u8; 64]);
        assert_eq!(gl.load_texture_internal("*lightmap0", 128, 128, &[0u8; 16]), 0);
        gl.set_texture_type(42, TEX_LIGHTMAP);
        gl.free_texture(42);
        gl.begin_polygon();
        gl.tex_coord2f(0.5, 0.25);
        gl.vertex3fv([1.0, 2.0, 3.0]);
        gl.end_polygon();
        gl.enable("GL_BLEND");
        gl.disable("GL_FOG");
        gl.blend_func("GL_ONE", "GL_ONE");
        gl.tex_env_mode("GL_MODULATE");
        gl.depth_mask(false);
        gl.depth_func("GL_EQUAL");
        gl.color4f(1.0, 1.0, 1.0, 1.0);
        gl.color4ub(255, 255, 255, 255);
        gl.polygon_mode("GL_LINE");
        gl.bind_buffer(7);
        gl.delete_buffer(7);
        gl.draw_elements(&[0, 1, 2]);
        // Алиас старого имени ведёт себя так же.
        let mut legacy: TodoGl = NoopGl;
        assert_eq!(legacy.load_texture_internal("x", 1, 1, &[]), 0);
    }

    #[test]
    fn gl_name_enums_match_c_values() {
        assert_eq!(gl_cap_enum("GL_FOG"), Some(0x0B60));
        assert_eq!(gl_cap_enum("GL_BLEND"), Some(0x0BE2));
        assert_eq!(gl_cap_enum("GL_ALPHA_TEST"), Some(0x0BC0));
        assert_eq!(gl_cap_enum("GL_TEXTURE_2D"), Some(GL_TEXTURE_2D));
        assert_eq!(gl_cap_enum("GL_DEPTH_TEST"), Some(0x0B71));
        assert_eq!(gl_cap_enum("GL_BOGUS"), None);
        assert_eq!(gl_blend_enum("GL_ONE"), Some(0x0001));
        assert_eq!(gl_blend_enum("GL_ZERO"), Some(0x0000));
        assert_eq!(gl_blend_enum("GL_SRC_ALPHA"), Some(0x0302));
        assert_eq!(gl_blend_enum("GL_ONE_MINUS_SRC_ALPHA"), Some(0x0303));
        assert_eq!(gl_blend_enum("GL_DST_COLOR"), Some(0x0306));
        assert_eq!(gl_blend_enum("GL_SRC_COLOR"), Some(0x0300));
        assert_eq!(gl_blend_enum("GL_NOPE"), None);
        assert_eq!(gl_tex_env_enum("GL_REPLACE"), Some(0x1E01));
        assert_eq!(gl_tex_env_enum("GL_MODULATE"), Some(0x2100));
        assert_eq!(gl_tex_env_enum("GL_DECAL"), Some(0x2101));
        assert_eq!(gl_depth_func_enum("GL_EQUAL"), Some(0x0202));
        assert_eq!(gl_depth_func_enum("GL_LEQUAL"), Some(0x0203));
        assert_eq!(gl_polygon_mode_enum("GL_LINE"), Some(0x1B01));
        assert_eq!(gl_polygon_mode_enum("GL_FILL"), Some(0x1B02));
        assert_eq!(gl_polygon_mode_enum("GL_BOGUS"), None);
    }

    #[test]
    fn real_gl_bookkeeping_without_context() {
        // Только локальная книга типов текстур: GL-функции без контекста не дёргаем.
        let mut gl = RealGl::with_default_texture(9);
        assert_eq!(gl.default_texture, 9);
        assert_eq!(gl.active_tmu(), 0);
        assert_eq!(gl.texture_type(42), None);
        gl.set_texture_type(42, TEX_LIGHTMAP);
        gl.set_texture_type(0, TEX_LIGHTMAP); // 0 игнорируется, как в free-guard'ах C
        assert_eq!(gl.texture_type(42), Some(TEX_LIGHTMAP));
        assert_eq!(gl.texture_type(0), None);
        assert_eq!(gl.texture_name(42), None);
        let g2 = RealGl::new();
        assert_eq!(g2.default_texture, 0);
    }
}












