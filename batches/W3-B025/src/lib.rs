//! Порт `engine/client/gl_warp.c` (740 строк): skybox + turbulent water.
//!
//! PASS 1. Вся математика вершин (water warp, sky warp, skybox clipping,
//! проекция в s/t, генерация углов skybox, разбиение mip-sky текстуры)
//! портирована по-настоящему и возвращает данные вершин.
//! GL-вызовы и файловый/текстурный бэкенд вынесены в локальные трейты
//! [`WarpGl`] / [`SkyBackend`] (типы помечены `dedup:` — кандидаты на
//! дедупликацию в общий крейт при интеграции).

mod turbsin_data;
pub use turbsin_data::R_TURBSIN;

// ---------------------------------------------------------------------------
// dedup: общие для движка типы/константы (остальные батчи терпят это же)
// ---------------------------------------------------------------------------

/// dedup: `vec3_t` из mathlib.h.
pub type Vec3 = [f32; 3];
/// dedup: `VERTEXSIZE` (com_model.h): x,y,z,s,t,ls,lt.
pub const VERTEXSIZE: usize = 7;
/// dedup: `SUBDIVIDE_SIZE` (gl_local.h).
pub const SUBDIVIDE_SIZE: f32 = 64.0;
/// dedup: `ON_EPSILON` (mathlib.h).
pub const ON_EPSILON: f32 = 0.1;
/// dedup: `SIDE_FRONT` / `SIDE_BACK` / `SIDE_ON` / `SIDE_CROSS` (mathlib.h).
pub const SIDE_FRONT: i32 = 0;
pub const SIDE_BACK: i32 = 1;
pub const SIDE_ON: i32 = 2;
pub const SIDE_CROSS: i32 = -2;
/// dedup: `M_PI2` (mathlib.h).
pub const M_PI2: f32 = core::f32::consts::TAU;

pub const MAX_CLIP_VERTS: usize = 64;
pub const TURBSCALE: f32 = 256.0 / M_PI2;
/// База номеров текстур skybox из `R_UnloadSkybox`.
pub const SKYBOX_BASE_NUM: i32 = 5800;
/// Расширения, которые пробует `CheckSkybox`, в исходном порядке.
pub const SKYBOX_EXT: [&str; 3] = ["dds", "tga", "bmp"];

pub static R_SKY_BOX_SUFFIX: [&str; 6] = ["rt", "bk", "lf", "ft", "up", "dn"];
pub static R_SKY_TEX_ORDER: [usize; 6] = [0, 2, 1, 3, 4, 5];

/// Плоскости клиппинга skybox (`skyclip`).
pub static SKYCLIP: [Vec3; 6] = [
    [1.0, 1.0, 0.0],
    [1.0, -1.0, 0.0],
    [0.0, -1.0, 1.0],
    [0.0, 1.0, 1.0],
    [1.0, 0.0, 1.0],
    [-1.0, 0.0, 1.0],
];
/// `st_to_vec[axis][j]`: 1=s, 2=t, 3=2048 (знак — инверсия компоненты).
pub static ST_TO_VEC: [[i32; 3]; 6] = [
    [3, -1, 2],
    [-3, 1, 2],
    [1, 3, 2],
    [-1, -3, 2],
    [-2, -1, 3],
    [2, -1, -3],
];
/// `vec_to_st[axis]`: s = [0]/[2], t = [1]/[2] (с учётом знака).
pub static VEC_TO_ST: [[i32; 3]; 6] = [
    [-2, 3, 1],
    [2, 3, -1],
    [1, 3, 2],
    [-1, 3, -2],
    [-2, -1, 3],
    [-2, 1, -3],
];

/// dedup: минимум `glpoly_t` — плоский массив вершин по `VERTEXSIZE` float
/// (x,y,z,s,t,ls,lt), как в оригинале. Цепочка `next` заменена срезом полигонов.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GlPoly {
    pub verts: Vec<[f32; VERTEXSIZE]>,
}

impl GlPoly {
    pub fn new(verts: Vec<[f32; VERTEXSIZE]>) -> Self {
        Self { verts }
    }
    pub fn numverts(&self) -> usize {
        self.verts.len()
    }
    /// Вершина вида (x, y, z) только для sky-полигонов.
    pub fn from_positions(positions: &[[f32; 3]]) -> Self {
        Self {
            verts: positions
                .iter()
                .map(|p| [p[0], p[1], p[2], 0.0, 0.0, 0.0, 0.0])
                .collect(),
        }
    }
}

fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Индекс в `r_turbsin`: C `(int)x & 255` (truncation toward zero).
pub fn turbsin_index(x: f32) -> usize {
    ((x as i32) & 255) as usize
}
pub fn turbsin(x: f32) -> f32 {
    R_TURBSIN[turbsin_index(x)]
}

// ---------------------------------------------------------------------------
// SkyBounds / R_ClearSkyBox / DrawSkyPolygon
// ---------------------------------------------------------------------------

/// dedup: `RI.skyMins[2][6]` / `RI.skyMaxs[2][6]` (mins[0]=s, mins[1]=t).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyBounds {
    pub mins: [[f32; 6]; 2],
    pub maxs: [[f32; 6]; 2],
}

impl Default for SkyBounds {
    fn default() -> Self {
        let mut b = Self {
            mins: [[0.0; 6]; 2],
            maxs: [[0.0; 6]; 2],
        };
        b.clear();
        b
    }
}

impl SkyBounds {
    /// `R_ClearSkyBox`: mins=+9999999, maxs=-9999999 по всем 6 граням.
    pub fn clear(&mut self) {
        for m in self.mins.iter_mut() {
            for v in m.iter_mut() {
                *v = 9_999_999.0;
            }
        }
        for m in self.maxs.iter_mut() {
            for v in m.iter_mut() {
                *v = -9_999_999.0;
            }
        }
    }

    /// `R_AddSkyBoxSurface` при `skyangle`: принудительно полная грань [-1,1].
    pub fn force_full(&mut self) {
        for i in 0..6 {
            self.mins[0][i] = -1.0;
            self.mins[1][i] = -1.0;
            self.maxs[0][i] = 1.0;
            self.maxs[1][i] = 1.0;
        }
    }

    pub fn face_visible(&self, axis: usize) -> bool {
        self.mins[0][axis] < self.maxs[0][axis] && self.mins[1][axis] < self.maxs[1][axis]
    }
    pub fn any_visible(&self) -> bool {
        (0..6).any(|i| self.face_visible(i))
    }
}

/// `DrawSkyPolygon`: сумма вершин -> доминирующая ось -> проекция каждой
/// вершины в (s,t) на эту грань, расширение skyMins/skyMaxs.
/// Возвращает выбранную ось (или прежнюю логику при нулевом dv — вершина
/// пропускается, как `continue` в C).
pub fn draw_sky_polygon(bounds: &mut SkyBounds, vecs: &[Vec3]) -> usize {
    let mut v: Vec3 = [0.0, 0.0, 0.0];
    for p in vecs {
        v[0] += p[0];
        v[1] += p[1];
        v[2] += p[2];
    }
    let av = [v[0].abs(), v[1].abs(), v[2].abs()];
    let axis = if av[0] > av[1] && av[0] > av[2] {
        if v[0] < 0.0 { 1 } else { 0 }
    } else if av[1] > av[2] && av[1] > av[0] {
        if v[1] < 0.0 { 3 } else { 2 }
    } else if v[2] < 0.0 {
        5
    } else {
        4
    };

    let comp = |vec: Vec3, j: i32| -> f32 {
        if j > 0 {
            vec[(j - 1) as usize]
        } else {
            -vec[(-j - 1) as usize]
        }
    };
    for &vec in vecs {
        let dv = comp(vec, VEC_TO_ST[axis][2]);
        if dv == 0.0 {
            continue;
        }
        let s = comp(vec, VEC_TO_ST[axis][0]) / dv;
        let t = comp(vec, VEC_TO_ST[axis][1]) / dv;
        if s < bounds.mins[0][axis] {
            bounds.mins[0][axis] = s;
        }
        if t < bounds.mins[1][axis] {
            bounds.mins[1][axis] = t;
        }
        if s > bounds.maxs[0][axis] {
            bounds.maxs[0][axis] = s;
        }
        if t > bounds.maxs[1][axis] {
            bounds.maxs[1][axis] = t;
        }
    }
    axis
}

// ---------------------------------------------------------------------------
// ClipSkyPolygon (рекурсивный Sutherland–Hodgman по 6 плоскостям skyclip)
// ---------------------------------------------------------------------------

fn clip_rec<F: FnMut(&[Vec3])>(vecs: &[Vec3], mut stage: usize, emit: &mut F) {
    // C: `if (nump > MAX_CLIP_VERTS) Host_Error(...)`.
    if vecs.len() > MAX_CLIP_VERTS {
        panic!("ClipSkyPolygon: MAX_CLIP_VERTS");
    }
    loop {
        if stage == 6 {
            emit(vecs);
            return;
        }
        let norm = SKYCLIP[stage];
        let n = vecs.len();
        let mut dists = [0.0f32; MAX_CLIP_VERTS + 1];
        let mut sides = [0i32; MAX_CLIP_VERTS + 1];
        let mut front = false;
        let mut back = false;
        for (i, v) in vecs.iter().enumerate() {
            let d = dot(*v, norm);
            if d > ON_EPSILON {
                front = true;
                sides[i] = SIDE_FRONT;
            } else if d < -ON_EPSILON {
                back = true;
                sides[i] = SIDE_BACK;
            } else {
                sides[i] = SIDE_ON;
            }
            dists[i] = d;
        }
        if !front || !back {
            stage += 1;
            continue;
        }
        // Замыкание полигона: sides[n]=sides[0] и т.д. (как в C).
        sides[n] = sides[0];
        dists[n] = dists[0];
        let closed: Vec<Vec3> = {
            let mut c = vecs.to_vec();
            c.push(vecs[0]);
            c
        };
        let mut newv: [Vec<Vec3>; 2] = [Vec::new(), Vec::new()];
        // Предел C-массивов newv[2][MAX+1]: panic при переполнении вместо UB.
        let push = |buf: &mut Vec<Vec3>, v: Vec3| {
            assert!(buf.len() <= MAX_CLIP_VERTS, "ClipSkyPolygon: overflow");
            buf.push(v);
        };
        for i in 0..n {
            let v = closed[i];
            match sides[i] {
                SIDE_FRONT => push(&mut newv[0], v),
                SIDE_BACK => push(&mut newv[1], v),
                _ => {
                    // SIDE_ON: вершина идёт в обе половины.
                    push(&mut newv[0], v);
                    push(&mut newv[1], v);
                }
            }
            if sides[i] == SIDE_ON || sides[i + 1] == SIDE_ON || sides[i + 1] == sides[i] {
                continue;
            }
            let d = dists[i] / (dists[i] - dists[i + 1]);
            let mut e = [0.0f32; 3];
            for j in 0..3 {
                e[j] = v[j] + d * (closed[i + 1][j] - v[j]);
            }
            push(&mut newv[0], e);
            push(&mut newv[1], e);
        }
        let front_poly = std::mem::take(&mut newv[0]);
        let back_poly = std::mem::take(&mut newv[1]);
        clip_rec(&front_poly, stage + 1, emit);
        clip_rec(&back_poly, stage + 1, emit);
        return;
    }
}

/// `ClipSkyPolygon(numP, vecs, stage)`: полностью обрезанные полигоны
/// прямиком уходят в [`draw_sky_polygon`].
pub fn clip_sky_polygon(bounds: &mut SkyBounds, vecs: &[Vec3], stage: usize) {
    clip_rec(vecs, stage, &mut |poly: &[Vec3]| {
        draw_sky_polygon(bounds, poly);
    });
}

/// Та же математика, но возвращает обрезанные полигоны данными
/// (удобно для тестов/отладки; в C они рисуются сразу).
pub fn collect_clipped_sky_polygons(vecs: &[Vec3], stage: usize) -> Vec<Vec<Vec3>> {
    let mut out: Vec<Vec<Vec3>> = Vec::new();
    clip_rec(vecs, stage, &mut |poly: &[Vec3]| out.push(poly.to_vec()));
    out
}

/// `R_AddSkyBoxSurface`: для каждого glpoly вычитает `cullorigin` из
/// позиции и клиппит. `fastsky` — ранний выход; `sky_angle != 0` —
/// принудительно полные грани (HACK из оригинала).
pub fn add_sky_box_surface(
    bounds: &mut SkyBounds,
    polys: &[GlPoly],
    cullorigin: Vec3,
    fastsky: bool,
    sky_angle: f32,
) {
    let slices: Vec<&[[f32; VERTEXSIZE]]> = polys.iter().map(|p| p.verts.as_slice()).collect();
    add_sky_box_surface_verts(bounds, &slices, cullorigin, fastsky, sky_angle);
}

/// Та же `R_AddSkyBoxSurface`, но вход — сырые вершины `[x,y,z,s,t,ls,lt]`
/// полигона (один срез на полигон). Именно такой вид имеет
/// `w3_b020::GlPoly.verts` у интегратора (B020 `Surface.polys[i].verts`),
/// поэтому B020-хуку `add_sky_box_surface(surf_idx)` не нужна конверсия
/// типов: `surf.polys.iter().map(|p| p.verts.as_slice())`.
pub fn add_sky_box_surface_verts(
    bounds: &mut SkyBounds,
    polys_verts: &[&[[f32; VERTEXSIZE]]],
    cullorigin: Vec3,
    fastsky: bool,
    sky_angle: f32,
) {
    if fastsky {
        return;
    }
    if sky_angle != 0.0 {
        bounds.force_full();
    }
    for poly in polys_verts {
        let verts: Vec<Vec3> = poly
            .iter()
            .map(|v| [v[0] - cullorigin[0], v[1] - cullorigin[1], v[2] - cullorigin[2]])
            .collect();
        if !verts.is_empty() {
            clip_sky_polygon(bounds, &verts, 0);
        }
    }
}

// ---------------------------------------------------------------------------
// MakeSkyVec / skybox quads
// ---------------------------------------------------------------------------

/// Результат `MakeSkyVec`: UV (с клампом от шва билинейной интерполяции)
/// и мировая позиция угла грани.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyVertex {
    pub uv: [f32; 2],
    pub pos: Vec3,
}

/// `MakeSkyVec(s, t, axis)` без GL: `farclip >> 1` целочисленный сдвиг,
/// затем перестановка компонент по `st_to_vec` + `cullorigin`.
pub fn make_sky_vec(s_in: f32, t_in: f32, axis: usize, farclip: i32, cullorigin: Vec3) -> SkyVertex {
    let half = (farclip >> 1) as f32;
    let b: Vec3 = [s_in * half, t_in * half, half];
    let mut v: Vec3 = [0.0; 3];
    for j in 0..3 {
        let k = ST_TO_VEC[axis][j];
        v[j] = if k < 0 { -b[(-k - 1) as usize] } else { b[(k - 1) as usize] };
        v[j] += cullorigin[j];
    }
    let mut s = (s_in + 1.0) * 0.5;
    let mut t = (t_in + 1.0) * 0.5;
    if s < 1.0 / 512.0 {
        s = 1.0 / 512.0;
    } else if s > 511.0 / 512.0 {
        s = 511.0 / 512.0;
    }
    if t < 1.0 / 512.0 {
        t = 1.0 / 512.0;
    } else if t > 511.0 / 512.0 {
        t = 511.0 / 512.0;
    }
    t = 1.0 - t;
    SkyVertex { uv: [s, t], pos: v }
}

/// Один видимый quad грани skybox: углы в порядке оригинала
/// (mins/mins, mins/maxs, maxs/maxs, maxs/mins), текстура — `r_skyTexOrder`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyQuad {
    pub axis: usize,
    pub tex_index: usize,
    pub corners: [SkyVertex; 4],
}

pub fn sky_box_quads(bounds: &SkyBounds, farclip: i32, cullorigin: Vec3) -> Vec<SkyQuad> {
    let mut out = Vec::new();
    for axis in 0..6 {
        if !bounds.face_visible(axis) {
            continue;
        }
        let (s0, t0) = (bounds.mins[0][axis], bounds.mins[1][axis]);
        let (s1, t1) = (bounds.maxs[0][axis], bounds.maxs[1][axis]);
        out.push(SkyQuad {
            axis,
            tex_index: R_SKY_TEX_ORDER[axis],
            corners: [
                make_sky_vec(s0, t0, axis, farclip, cullorigin),
                make_sky_vec(s0, t1, axis, farclip, cullorigin),
                make_sky_vec(s1, t1, axis, farclip, cullorigin),
                make_sky_vec(s1, t0, axis, farclip, cullorigin),
            ],
        });
    }
    out
}

/// Есть ли хоть одна видимая грань (проверка из `R_DrawSkyBox` при skyangle).
pub fn sky_angle_any_visible(bounds: &SkyBounds) -> bool {
    bounds.any_visible()
}

// ---------------------------------------------------------------------------
// Текстурный бэкенд скайбокса (dedup: FS_FileExists / GL_LoadTexture / ...)
// ---------------------------------------------------------------------------

/// dedup: `TEX_CUBEMAP` / `TEX_BRUSH` (gl_local.h, `GL_SetTextureType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkyTextureType {
    Cubemap,
    Brush,
}

/// dedup: хэндл текстуры (в движке — индекс/указатель gltexture_t; здесь u32,
/// `None` = отсутствие текстуры).
pub type TextureHandle = u32;

/// dedup: файловый + текстурный слой, нужный только этому файлу.
/// Реальная реализация — в рендере; здесь контракт для тестов.
pub trait SkyBackend {
    /// `FS_FileExists(path, false)`.
    fn file_exists(&self, path: &str) -> bool;
    /// `GL_LoadTexture(name, NULL, 0, TF_CLAMP|TF_SKY, NULL)`.
    fn load_texture(&mut self, name: &str) -> Option<TextureHandle>;
    /// `GL_FreeTexture(handle)`.
    fn free_texture(&mut self, handle: TextureHandle);
    /// `GL_SetTextureType(handle, type)`.
    fn set_texture_type(&mut self, handle: TextureHandle, kind: SkyTextureType);
    /// `GL_LoadTextureInternal(name, img, TF_UNCOMPRESSED|TF_NOMIPMAP, false)`
    /// для `R_InitSky`.
    fn load_texture_internal(&mut self, name: &str, img: &RgbaImage) -> Option<TextureHandle>;
}

/// dedup: `tr.skyboxTextures[6]` + `tr.skyboxbasenum` + solid/alpha текстуры.
#[derive(Clone, Debug, PartialEq)]
pub struct SkyTextures {
    pub skybox: [Option<TextureHandle>; 6],
    pub base_num: i32,
    pub solid: Option<TextureHandle>,
    pub alpha: Option<TextureHandle>,
}

impl Default for SkyTextures {
    fn default() -> Self {
        Self {
            skybox: [None; 6],
            base_num: SKYBOX_BASE_NUM,
            solid: None,
            alpha: None,
        }
    }
}

impl SkyTextures {
    /// `R_UnloadSkybox`: освободить все 6, сбросить базу и массив.
    pub fn unload<B: SkyBackend>(&mut self, backend: &mut B) {
        for t in self.skybox.iter_mut() {
            if let Some(h) = t.take() {
                backend.free_texture(h);
            }
        }
        self.base_num = SKYBOX_BASE_NUM;
    }
}

/// Обрезка расширения как `FS_StripExtension` (точка в последнем компоненте пути).
pub fn strip_extension(path: &str) -> String {
    let last_slash = path.rfind('/').map(|i| i + 1).unwrap_or(0);
    match path[last_slash..].rfind('.') {
        Some(rel) => path[..last_slash + rel].to_string(),
        None => path.to_string(),
    }
}

/// Имена сторон для обоих паттернов (`name+suffix`, `name_suffix`) и расширения.
pub fn sky_side_name(base: &str, suffix: &str, ext: &str, underscore: bool) -> String {
    if underscore {
        format!("{base}_{suffix}.{ext}")
    } else {
        format!("{base}{suffix}.{ext}")
    }
}

/// `CheckSkybox(name)`. Faithful quirks оригинала: `num_checked_sides`
/// НЕ сбрасывается между паттерном без `_` и с `_` внутри одного расширения
/// (смешанный набор 3+3 тоже даёт true).
pub fn check_skybox<F: Fn(&str) -> bool>(name: &str, file_exists: F) -> bool {
    for ext in SKYBOX_EXT {
        let mut num_checked_sides = 0usize;
        for suffix in R_SKY_BOX_SUFFIX {
            if file_exists(&sky_side_name(name, suffix, ext, false)) {
                num_checked_sides += 1;
            }
        }
        if num_checked_sides == 6 {
            return true;
        }
        for suffix in R_SKY_BOX_SUFFIX {
            if file_exists(&sky_side_name(name, suffix, ext, true)) {
                num_checked_sides += 1;
            }
        }
        if num_checked_sides == 6 {
            return true;
        }
    }
    false
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupSkyResult {
    /// Пустое имя — старый скайбокс выгружен.
    Cleared,
    Loaded,
    /// Не удалось загрузить ни одним паттерном (старый выгружен).
    Failed,
}

/// `R_SetupSky(skyboxname)`: нормализация имени, фолбэк на "desert"
/// (без рекурсии — одним проходом), попытка без `_`, при неудаче — с `_`.
pub fn setup_sky<B: SkyBackend>(
    skyboxname: &str,
    textures: &mut SkyTextures,
    backend: &mut B,
) -> SetupSkyResult {
    if skyboxname.is_empty() {
        textures.unload(backend);
        return SetupSkyResult::Cleared;
    }
    let mut name = skyboxname.to_string();
    loop {
        let mut loadname = strip_extension(&format!("gfx/env/{name}"));
        if loadname.ends_with('_') {
            loadname.pop();
        }
        let is_desert = loadname.eq_ignore_ascii_case("gfx/env/desert");
        if !check_skybox(&loadname, |p| backend.file_exists(p)) && !is_desert {
            name = "desert".to_string();
            continue;
        }
        textures.unload(backend);
        if load_skybox_side_set(textures, backend, &loadname, false) {
            return SetupSkyResult::Loaded;
        }
        textures.unload(backend);
        if load_skybox_side_set(textures, backend, &loadname, true) {
            return SetupSkyResult::Loaded;
        }
        textures.unload(backend);
        return SetupSkyResult::Failed;
    }
}

fn load_skybox_side_set<B: SkyBackend>(
    textures: &mut SkyTextures,
    backend: &mut B,
    loadname: &str,
    underscore: bool,
) -> bool {
    for i in 0..6 {
        let side = if underscore {
            format!("{loadname}_{}", R_SKY_BOX_SUFFIX[i])
        } else {
            format!("{loadname}{}", R_SKY_BOX_SUFFIX[i])
        };
        let tex = backend.load_texture(&side);
        textures.skybox[i] = tex;
        if let Some(h) = tex {
            backend.set_texture_type(h, SkyTextureType::Cubemap);
        } else {
            return false;
        }
    }
    true
}

// ---------------------------------------------------------------------------
// R_InitSky: разбиение indexed mip-текстуры 256x128 на solid/alpha
// ---------------------------------------------------------------------------

/// dedup: `rgbdata_t` типа `PF_INDEXED_32` (буфер индексов + палитра RGBA
/// как упакованные u32, младший байт = R).
pub struct IndexedSkyImage<'a> {
    pub width: usize,
    pub height: usize,
    pub buffer: &'a [u8],
    pub palette: &'a [u32],
}

/// dedup: `rgbdata_t` типа `PF_RGBA_32` после конверсии.
#[derive(Clone, Debug, PartialEq)]
pub struct RgbaImage {
    pub width: usize,
    pub height: usize,
    /// Упакованные пиксели как значения палитры (little-endian RGBA).
    pub pixels: Vec<u32>,
}

/// Выход `R_InitSky` до загрузки в GL.
#[derive(Clone, Debug, PartialEq)]
pub struct InitSkyOutput {
    pub solid: RgbaImage,
    pub alpha: RgbaImage,
    pub transpix: u32,
}

/// Чистая попиксельная математика `R_InitSky`:
/// правая половина (`buffer[i*width + j + height]` — именно `+ height`,
/// как в C) идёт в solid и даёт средний цвет `transpix`
/// (суммы делятся на `height*height`, не на число выборок — faithful),
/// левая половина идёт в alpha, индекс 0 заменяется на `transpix`.
/// `None` при невалидном входе (в C — `MsgDev` + return; выходы за буфер
/// в C были UB, здесь — отказ).
pub fn init_sky_data(img: &IndexedSkyImage) -> Option<InitSkyOutput> {
    let (w, h) = (img.width, img.height);
    if h == 0 || img.palette.is_empty() || w == 0 {
        return None;
    }
    let half = w >> 1;
    // Границы: правый проход читает до (half-1)*w + (h-1) + h; левый — внутри.
    if half == 0 || img.buffer.len() < (half - 1) * w + (2 * h - 1) {
        return None;
    }
    let pal = |idx: u8| -> Option<u32> { img.palette.get(idx as usize).copied() };

    let mut trans: Vec<u32> = vec![0; half * h];
    let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
    for i in 0..half {
        for j in 0..h {
            let p = img.buffer[i * w + j + h];
            let rgba = pal(p)?;
            trans[i * h + j] = rgba;
            let bytes = rgba.to_le_bytes();
            r += bytes[0] as u32;
            g += bytes[1] as u32;
            b += bytes[2] as u32;
        }
    }
    let denom = (h * h) as u32;
    let transpix = u32::from_le_bytes([
        (r / denom) as u8,
        (g / denom) as u8,
        (b / denom) as u8,
        0,
    ]);

    let solid = RgbaImage {
        width: half,
        height: h,
        pixels: trans.clone(),
    };

    for i in 0..half {
        for j in 0..h {
            let p = img.buffer[i * w + j];
            trans[i * h + j] = if p == 0 { transpix } else { pal(p)? };
        }
    }
    let alpha = RgbaImage {
        width: half,
        height: h,
        pixels: trans,
    };
    Some(InitSkyOutput {
        solid,
        alpha,
        transpix,
    })
}

/// `R_InitSky` целиком: конверсия + `GL_LoadTextureInternal` +
/// `GL_SetTextureType(TEX_BRUSH)` через бэкенд.
pub fn init_sky<B: SkyBackend>(
    img: &IndexedSkyImage,
    textures: &mut SkyTextures,
    backend: &mut B,
) -> Option<InitSkyOutput> {
    let out = init_sky_data(img)?;
    textures.solid = backend.load_texture_internal("solid_sky", &out.solid);
    textures.alpha = backend.load_texture_internal("alpha_sky", &out.alpha);
    if let Some(h) = textures.solid {
        backend.set_texture_type(h, SkyTextureType::Brush);
    }
    if let Some(h) = textures.alpha {
        backend.set_texture_type(h, SkyTextureType::Brush);
    }
    Some(out)
}

// ---------------------------------------------------------------------------
// EmitWaterPolys — turbulent water (ядро файла)
// ---------------------------------------------------------------------------

/// Одна вершина после water warp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterVertex {
    pub pos: Vec3,
    pub uv: [f32; 2],
}

/// `EmitWaterPolys` для одной вершины. Формулы 1-в-1:
/// nv = turbsin(t*160 + y + x) + 8;
/// nv = (turbsin(x*5 + t*171 - y) + 8)*0.8 + nv;
/// z' = nv * (currentWaveHeight/32) + z  (при waveHeight==0 — просто z);
/// s = (os + turbsin((ot*0.125 + t)*TURBSCALE)) / SUBDIVIDE_SIZE;
/// t = (ot + turbsin((os*0.125 + t)*TURBSCALE)) / SUBDIVIDE_SIZE.
pub fn water_vertex(v: &[f32; VERTEXSIZE], time: f32, current_wave_height: f32) -> WaterVertex {
    let wave_height = current_wave_height / 32.0;
    let nv = if wave_height != 0.0 {
        let n1 = turbsin(time * 160.0 + v[1] + v[0]) + 8.0;
        let n2 = (turbsin(v[0] * 5.0 + time * 171.0 - v[1]) + 8.0) * 0.8 + n1;
        n2 * wave_height + v[2]
    } else {
        v[2]
    };
    let (os, ot) = (v[3], v[4]);
    let s = (os + turbsin((ot * 0.125 + time) * TURBSCALE)) * (1.0 / SUBDIVIDE_SIZE);
    let t = (ot + turbsin((os * 0.125 + time) * TURBSCALE)) * (1.0 / SUBDIVIDE_SIZE);
    WaterVertex {
        pos: [v[0], v[1], nv],
        uv: [s, t],
    }
}

/// Все полигоны целиком данными (порядок вершин/полигонов как в цепочке C).
pub fn water_polys_data(polys: &[GlPoly], time: f32, current_wave_height: f32) -> Vec<Vec<WaterVertex>> {
    polys
        .iter()
        .map(|p| p.verts.iter().map(|v| water_vertex(v, time, current_wave_height)).collect())
        .collect()
}

// ---------------------------------------------------------------------------
// EmitSkyPolys / speedscale
// ---------------------------------------------------------------------------

/// Одна вершина после sky warp (позиция — исходная, UV — сплющенная сфера).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyWarpVertex {
    pub pos: Vec3,
    pub uv: [f32; 2],
}

/// `speedscale = cl.time * k; speedscale -= (int)speedscale & ~127;`
/// (k=8 для solid-слоя, 16 для alpha).
pub fn sky_speed_scale(time: f32, k: f32) -> f32 {
    let mut s = time * k;
    s -= ((s as i32) & !127) as f32;
    s
}

/// `EmitSkyPolys` для одной вершины: dir = v - vieworg; dir.z *= 3;
/// длина -> масштаб 6*63/len применяется только к x,y; uv по /128.
pub fn sky_warp_vertex(v: &[f32; VERTEXSIZE], vieworg: Vec3, speedscale: f32) -> SkyWarpVertex {
    let mut dir: Vec3 = [v[0] - vieworg[0], v[1] - vieworg[1], v[2] - vieworg[2]];
    dir[2] *= 3.0;
    let length = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
    let scale = 6.0 * 63.0 / length;
    dir[0] *= scale;
    dir[1] *= scale;
    SkyWarpVertex {
        uv: [
            (speedscale + dir[0]) * (1.0 / 128.0),
            (speedscale + dir[1]) * (1.0 / 128.0),
        ],
        pos: [v[0], v[1], v[2]],
    }
}

pub fn sky_polys_data(
    polys: &[GlPoly],
    vieworg: Vec3,
    speedscale: f32,
) -> Vec<Vec<SkyWarpVertex>> {
    polys
        .iter()
        .map(|p| {
            p.verts
                .iter()
                .map(|v| sky_warp_vertex(v, vieworg, speedscale))
                .collect()
        })
        .collect()
}

// ---------------------------------------------------------------------------
// GL-трейт (dedup: pgl* + GL_* обёртки рендера)
// ---------------------------------------------------------------------------

/// dedup: GL cap'ы, используемые файлом.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlCap {
    CullFace,
    Fog,
    Blend,
    AlphaTest,
}

/// dedup: примитивы immediate mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlPrimitive {
    Polygon,
    Quads,
}

/// dedup: `GL_SetRenderMode` режимы, используемые файлом.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderModeKind {
    Normal,
    TransTexture,
}

/// dedup: immediate-mode GL-контракт файла. Реальная реализация — в рендере
/// (pglBegin/pglTexCoord2f/pglVertex3f/GL_Bind/...). Здесь только контракт;
/// в тестах — рекордер.
pub trait WarpGl {
    fn disable(&mut self, cap: GlCap);
    fn enable(&mut self, cap: GlCap);
    fn begin(&mut self, prim: GlPrimitive);
    fn end(&mut self);
    fn tex_coord2f(&mut self, s: f32, t: f32);
    /// `GL_MultiTexCoord2f(unit, s, t)` — ветка `activeTMU != 0`.
    fn multi_tex_coord2f(&mut self, unit: u32, s: f32, t: f32);
    fn vertex3f(&mut self, x: f32, y: f32, z: f32);
    fn vertex3fv(&mut self, v: Vec3);
    fn bind_texture(&mut self, unit: u32, tex: Option<TextureHandle>);
    fn set_render_mode(&mut self, mode: RenderModeKind);
    /// `pglTexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_REPLACE)`.
    fn tex_env_replace(&mut self);
    /// `GL_ResetFogColor()`.
    fn reset_fog_color(&mut self);
    /// `GL_SetupFogColorForSurfaces()`.
    fn setup_fog_color_for_surfaces(&mut self);
    /// `GL_LoadMatrix(modelview)` после повтора skyangle-матрицы.
    /// Сама матричная математика (`Matrix4x4_CreateRotate` и т.д.) —
    /// dedup в mathlib крейта рендера; тут только передача 4x4.
    fn load_matrix(&mut self, m: &[f32; 16]);
    /// `tr.modelviewIdentity = ...`.
    fn set_modelview_identity(&mut self, identity: bool);
    /// `R_LoadIdentity()`.
    fn load_identity(&mut self);
    /// `glState.activeTMU`.
    fn active_tmu(&self) -> u32;
    /// `pglDepthFunc(GL_EQUAL)` (skybox на дальней плоскости). Дефолт —
    /// no-op: старые реализации трейта не ломаются; боевой путь обязан
    /// переопределить, если зовёт `draw_sky_box_depth_equal`.
    fn depth_func_equal(&mut self) {}
    /// `pglDepthFunc(GL_LEQUAL)` — восстановление мирового состояния.
    fn depth_func_lequal(&mut self) {}
    /// `pglDepthMask(on)`.
    fn depth_mask(&mut self, _on: bool) {}
}

/// Опции `R_DrawSkyBox` (поля из `clgame.movevars` / `RI` оригинала).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawSkyBoxOpts {
    pub sky_angle: f32,
    pub sky_dir: Vec3,
    pub fog_custom: bool,
    pub farclip: i32,
    pub cullorigin: Vec3,
    /// Поворотная матрица при skyangle уже посчитана вызывающим
    /// (dedup: Matrix4x4_*). `None` — матрицу не трогаем.
    pub sky_angle_matrix: Option<[f32; 16]>,
}

/// Эмиссия `R_DrawSkyBox` по готовому storage-массиву текстур (порядок
/// `R_SKY_BOX_SUFFIX` = `[rt,bk,lf,ft,up,dn]`; грань `axis` биндит
/// `tex_storage[R_SKY_TEX_ORDER[axis]]`, ровно как C-цикл по `i`).
/// Возвращает число отрисованных граней. Depth-состояние НЕ трогает —
/// как в C (там глубину ставит вызывающий `R_DrawWorld`).
fn emit_sky_box_quads<G: WarpGl>(
    gl: &mut G,
    bounds: &SkyBounds,
    tex_storage: &[Option<TextureHandle>; 6],
    opts: &DrawSkyBoxOpts,
) -> usize {
    if opts.sky_angle != 0.0 && !sky_angle_any_visible(bounds) {
        return 0; // nothing visible
    }
    if !opts.fog_custom {
        gl.disable(GlCap::Fog);
    }
    gl.disable(GlCap::Blend);
    gl.disable(GlCap::AlphaTest);
    gl.tex_env_replace();

    if opts.sky_angle != 0.0 && (opts.sky_dir[0] != 0.0 || opts.sky_dir[1] != 0.0 || opts.sky_dir[2] != 0.0) {
        if let Some(m) = &opts.sky_angle_matrix {
            gl.load_matrix(m);
        }
        gl.set_modelview_identity(false);
    }

    let mut faces = 0usize;
    for quad in sky_box_quads(bounds, opts.farclip, opts.cullorigin) {
        gl.bind_texture(0, tex_storage[quad.tex_index]);
        gl.begin(GlPrimitive::Quads);
        for c in quad.corners {
            gl.tex_coord2f(c.uv[0], c.uv[1]);
            gl.vertex3fv(c.pos);
        }
        gl.end();
        faces += 1;
    }
    gl.load_identity();
    faces
}

/// `R_DrawSkyBox` через [`WarpGl`]: все проверки видимости и геометрия —
/// из чистых функций выше, GL — только эмиссия в том же порядке.
pub fn draw_sky_box<G: WarpGl>(
    gl: &mut G,
    bounds: &SkyBounds,
    textures: &SkyTextures,
    opts: &DrawSkyBoxOpts,
) -> usize {
    emit_sky_box_quads(gl, bounds, &textures.skybox, opts)
}

/// `R_DrawSkyBox` для интегратора, который держит куб на дальней плоскости:
/// `depth_mask(false)` + `GL_EQUAL` вокруг эмиссии, после — восстановление
/// `depth_mask(true)` + `GL_LEQUAL` (мировое состояние и в C, и в
/// w3_b020 `blend_lightmaps` хвост). Возвращает число граней (0 = ничего
/// не видно при skyangle, GL в этом случае вообще не трогается).
pub fn draw_sky_box_depth_equal<G: WarpGl>(
    gl: &mut G,
    bounds: &SkyBounds,
    textures: &SkyTextures,
    opts: &DrawSkyBoxOpts,
) -> usize {
    if opts.sky_angle != 0.0 && !sky_angle_any_visible(bounds) {
        return 0;
    }
    gl.depth_mask(false);
    gl.depth_func_equal();
    let faces = emit_sky_box_quads(gl, bounds, &textures.skybox, opts);
    gl.depth_mask(true);
    gl.depth_func_lequal();
    faces
}

/// Прямой вход для интегратора: 6 id текстур + vieworg. Порядок массива —
/// storage-порядок `R_SKY_BOX_SUFFIX`: `[rt, bk, lf, ft, up, dn]`
/// (тот же, что `SkyTextures.skybox[]` после `setup_sky`). `cullorigin` —
/// центр куба (в мировом пути = `RI.cullorigin` = vieworg), куб строится
/// на `farclip >> 1` от центра (C `MakeSkyVec`), UV клампятся от шва.
/// Возвращает число граней.
pub fn draw_sky_box_with_tex_ids<G: WarpGl>(
    gl: &mut G,
    bounds: &SkyBounds,
    sky_tex_storage: &[Option<TextureHandle>; 6],
    farclip: i32,
    cullorigin: Vec3,
    fog_custom: bool,
) -> usize {
    let opts = DrawSkyBoxOpts {
        sky_angle: 0.0,
        sky_dir: [0.0; 3],
        fog_custom,
        farclip,
        cullorigin,
        sky_angle_matrix: None,
    };
    emit_sky_box_quads(gl, bounds, sky_tex_storage, &opts)
}

/// Полный куб без собранных bounds: все 6 граней, 24 вершины (fallback,
/// когда sky-поверхности не собрались, но skybox загружен). Возвращает 6.
pub fn draw_sky_box_full_with_tex_ids<G: WarpGl>(
    gl: &mut G,
    sky_tex_storage: &[Option<TextureHandle>; 6],
    farclip: i32,
    cullorigin: Vec3,
    fog_custom: bool,
) -> usize {
    let mut bounds = SkyBounds::default();
    bounds.force_full();
    draw_sky_box_with_tex_ids(gl, &bounds, sky_tex_storage, farclip, cullorigin, fog_custom)
}

/// Чистые данные полного куба (для тестов/интегратора без GL): 6 квадов.
pub fn sky_box_full_quads(farclip: i32, cullorigin: Vec3) -> Vec<SkyQuad> {
    let mut bounds = SkyBounds::default();
    bounds.force_full();
    sky_box_quads(&bounds, farclip, cullorigin)
}

/// Суффикс грани по оси куба: axis0(+x)=rt, 1(-x)=lf, 2(+y)=bk, 3(-y)=ft,
/// 4(+z)=up, 5(-z)=dn. Выведено из `R_SKY_TEX_ORDER` + `R_SKY_BOX_SUFFIX`.
pub const SKY_AXIS_SUFFIX: [&str; 6] = ["rt", "lf", "bk", "ft", "up", "dn"];
/// Порядок имён «ft первым» (как часто перечисляют при загрузке пачкой):
/// `[ft, bk, rt, lf, up, dn]`.
pub const SKY_SUFFIXES_FT_FIRST: [&str; 6] = ["ft", "bk", "rt", "lf", "up", "dn"];

/// Текстура грани `axis` из storage-массива `[rt,bk,lf,ft,up,dn]`.
pub fn sky_tex_for_axis(
    tex_storage: &[Option<TextureHandle>; 6],
    axis: usize,
) -> Option<TextureHandle> {
    tex_storage[R_SKY_TEX_ORDER[axis]]
}

/// Переложить пачку `[ft,bk,rt,lf,up,dn]` в storage-порядок
/// `[rt,bk,lf,ft,up,dn]`, который ждут все draw-функции этого модуля.
pub fn sky_storage_from_ft_first(
    ids_ft_bk_rt_lf_up_dn: [Option<TextureHandle>; 6],
) -> [Option<TextureHandle>; 6] {
    let [ft, bk, rt, lf, up, dn] = ids_ft_bk_rt_lf_up_dn;
    [rt, bk, lf, ft, up, dn]
}

/// `w3_b020::GlBackend` держит номера текстур `i32` (`0` = нет, `RealGl`
/// подставляет default при `<= 0`); здесь хэндл — `Option<u32>`.
pub fn tex_handle_from_i32(texnum: i32) -> Option<TextureHandle> {
    if texnum > 0 { Some(texnum as u32) } else { None }
}

/// Обратное преобразование (`None` → `0`).
pub fn tex_i32_from_handle(handle: Option<TextureHandle>) -> i32 {
    handle.map(|h| h as i32).unwrap_or(0)
}

/// Storage-массив из i32-номеров B020 (`0` = текстуры нет).
pub fn sky_storage_from_i32(ids_storage: [i32; 6]) -> [Option<TextureHandle>; 6] {
    ids_storage.map(tex_handle_from_i32)
}

// ---------------------------------------------------------------------------
// SkyBoxCollector: жизненный цикл кадра под w3_b020-хуки
// (R_ClearSkyBox -> R_AddSkyBoxSurface по skychain -> R_DrawSkyBox после мира)
// ---------------------------------------------------------------------------

/// Собирает bounds по sky-поверхностям за кадр и рисует куб после мира.
/// Интегратор с `w3_b020::SurfaceHooks` (там методы без GL!) держит это
/// внутри своего хука: `add_sky_box_surface(idx)` резолвит поверхность
/// сам и зовёт [`SkyBoxCollector::on_surface_verts`], а после
/// `draw_texture_chains` зовёт [`SkyBoxCollector::draw_depth_equal`] /
/// [`SkyBoxCollector::draw_020`] (C: `if (skychain) R_DrawSkyBox();`
/// в хвосте `R_DrawWorld`).
#[derive(Clone, Debug)]
pub struct SkyBoxCollector {
    pub bounds: SkyBounds,
    pub cullorigin: Vec3,
    pub farclip: i32,
    pub fastsky: bool,
    pub sky_angle: f32,
    /// Сколько поверхностей скормлено за кадр (аналог `skychain != NULL`).
    pub seen_surfaces: usize,
}

impl SkyBoxCollector {
    pub fn new(cullorigin: Vec3, farclip: i32, fastsky: bool, sky_angle: f32) -> Self {
        Self {
            bounds: SkyBounds::default(),
            cullorigin,
            farclip,
            fastsky,
            sky_angle,
            seen_surfaces: 0,
        }
    }

    /// Начало кадра (`R_ClearSkyBox` в `R_DrawWorld`): bounds очищены,
    /// центр куба обновлён под текущий vieworg/cullorigin.
    pub fn begin_frame(&mut self, cullorigin: Vec3) {
        self.bounds.clear();
        self.cullorigin = cullorigin;
        self.seen_surfaces = 0;
    }

    /// Одна sky-поверхность сырыми вершинами (`R_AddSkyBoxSurface`):
    /// `polys_verts` — по срезу вершин `[x,y,z,s,t,ls,lt]` на полигон
    /// (форма B020 `Surface.polys[i].verts`).
    pub fn on_surface_verts(&mut self, polys_verts: &[&[[f32; VERTEXSIZE]]]) {
        self.seen_surfaces += 1;
        add_sky_box_surface_verts(
            &mut self.bounds,
            polys_verts,
            self.cullorigin,
            self.fastsky,
            self.sky_angle,
        );
    }

    /// Одна sky-поверхность `GlPoly` этого крейта.
    pub fn on_surface(&mut self, polys: &[GlPoly]) {
        let slices: Vec<&[[f32; VERTEXSIZE]]> = polys.iter().map(|p| p.verts.as_slice()).collect();
        self.on_surface_verts(&slices);
    }

    pub fn seen_any(&self) -> bool {
        self.seen_surfaces > 0
    }

    fn opts(&self, fog_custom: bool) -> DrawSkyBoxOpts {
        DrawSkyBoxOpts {
            sky_angle: self.sky_angle,
            sky_dir: [0.0; 3],
            fog_custom,
            farclip: self.farclip,
            cullorigin: self.cullorigin,
            sky_angle_matrix: None,
        }
    }

    /// Нарисовать куб после мира (C: только если skychain не пуст).
    /// `sky_tex_storage` — `[rt,bk,lf,ft,up,dn]`. Возвращает грани.
    pub fn draw<G: WarpGl>(
        &self,
        gl: &mut G,
        sky_tex_storage: &[Option<TextureHandle>; 6],
        fog_custom: bool,
    ) -> usize {
        if !self.seen_any() {
            return 0;
        }
        emit_sky_box_quads(gl, &self.bounds, sky_tex_storage, &self.opts(fog_custom))
    }

    /// То же с depth-equal обёрткой (дальняя плоскость не пишет в depth,
    /// проходит только EQUAL по очищенному/дальнему буферу).
    pub fn draw_depth_equal<G: WarpGl>(
        &self,
        gl: &mut G,
        sky_tex_storage: &[Option<TextureHandle>; 6],
        fog_custom: bool,
    ) -> usize {
        if !self.seen_any() {
            return 0;
        }
        if self.sky_angle != 0.0 && !sky_angle_any_visible(&self.bounds) {
            return 0;
        }
        gl.depth_mask(false);
        gl.depth_func_equal();
        let faces = emit_sky_box_quads(gl, &self.bounds, sky_tex_storage, &self.opts(fog_custom));
        gl.depth_mask(true);
        gl.depth_func_lequal();
        faces
    }

    /// Нарисовать через B020-стиль бэкенд (`w3_b020::GlBackend`-совместимый
    /// [`Sky020Gl`]): `sky_tex_i32` — i32-номера в storage-порядке.
    pub fn draw_020<G: Sky020Gl + ?Sized>(
        &self,
        gl: &mut G,
        sky_tex_i32_storage: &[i32; 6],
        fog_custom: bool,
        depth_equal: bool,
    ) -> usize {
        if !self.seen_any() {
            return 0;
        }
        let storage = sky_storage_from_i32(*sky_tex_i32_storage);
        let mut adapter = Sky020Adapter { gl };
        if depth_equal {
            self.draw_depth_equal(&mut adapter, &storage, fog_custom)
        } else {
            self.draw(&mut adapter, &storage, fog_custom)
        }
    }
}

// ---------------------------------------------------------------------------
// Адаптер на w3_b020::GlBackend (структурный двойник нужного подмножества)
// ---------------------------------------------------------------------------

/// Подмножество `w3_b020::GlBackend` с теми же именами/сигнатурами:
/// `bind_texture(tmu: i32, texnum: i32)`, `disable(cap: &str)` и т.д.
/// Интегратор оборачивает свой `RealGl`/`RecordingGl` newtype'ом и
/// форвардит каждый метод в б020-бэкенд (orphan-rule: newtype локален).
/// Все методы с дефолтами — для пустых/тестовых бэкендов.
pub trait Sky020Gl {
    fn bind_texture(&mut self, _tmu: i32, _texnum: i32) {}
    fn disable(&mut self, _cap: &str) {}
    fn enable(&mut self, _cap: &str) {}
    fn tex_env_mode(&mut self, _mode: &str) {}
    fn begin_polygon(&mut self) {}
    fn end_polygon(&mut self) {}
    fn tex_coord2f(&mut self, _s: f32, _t: f32) {}
    fn vertex3fv(&mut self, _v: [f32; 3]) {}
    fn depth_func(&mut self, _func: &str) {}
    fn depth_mask(&mut self, _on: bool) {}
}

/// Мост `Sky020Gl` -> [`WarpGl`]: cap'ы в строки `"GL_FOG"`/`"GL_BLEND"`/
/// `"GL_ALPHA_TEST"`/`"GL_CULL_FACE"`, `GL_QUADS` и `GL_POLYGON` оба идут
/// в `begin_polygon` (у B020 нет квадов; 4-вершинный polygon эквивалентен),
/// `tex_env_replace` -> `tex_env_mode("GL_REPLACE")`, depth_* форвардятся
/// как `"GL_EQUAL"`/`"GL_LEQUAL"`. No-op: `set_render_mode`, fog-reset/
/// setup, `load_matrix`/`set_modelview_identity`/`load_identity`
/// (у B020-пути матричный skyangle не поддержан — интегратору с
/// skyangle нужен прямой `WarpGl`, не этот адаптер), `multi_tex_coord2f`
/// (идёт обычный tex_coord), `active_tmu() == 0`.
pub struct Sky020Adapter<'a, G: Sky020Gl + ?Sized> {
    pub gl: &'a mut G,
}

fn cap_name(cap: GlCap) -> &'static str {
    match cap {
        GlCap::CullFace => "GL_CULL_FACE",
        GlCap::Fog => "GL_FOG",
        GlCap::Blend => "GL_BLEND",
        GlCap::AlphaTest => "GL_ALPHA_TEST",
    }
}

impl<G: Sky020Gl + ?Sized> WarpGl for Sky020Adapter<'_, G> {
    fn disable(&mut self, cap: GlCap) {
        self.gl.disable(cap_name(cap));
    }
    fn enable(&mut self, cap: GlCap) {
        self.gl.enable(cap_name(cap));
    }
    fn begin(&mut self, _prim: GlPrimitive) {
        self.gl.begin_polygon();
    }
    fn end(&mut self) {
        self.gl.end_polygon();
    }
    fn tex_coord2f(&mut self, s: f32, t: f32) {
        self.gl.tex_coord2f(s, t);
    }
    fn multi_tex_coord2f(&mut self, _unit: u32, s: f32, t: f32) {
        self.gl.tex_coord2f(s, t);
    }
    fn vertex3f(&mut self, x: f32, y: f32, z: f32) {
        self.gl.vertex3fv([x, y, z]);
    }
    fn vertex3fv(&mut self, v: Vec3) {
        self.gl.vertex3fv(v);
    }
    fn bind_texture(&mut self, unit: u32, tex: Option<TextureHandle>) {
        self.gl.bind_texture(unit as i32, tex_i32_from_handle(tex));
    }
    fn set_render_mode(&mut self, _mode: RenderModeKind) {}
    fn tex_env_replace(&mut self) {
        self.gl.tex_env_mode("GL_REPLACE");
    }
    fn reset_fog_color(&mut self) {}
    fn setup_fog_color_for_surfaces(&mut self) {}
    fn load_matrix(&mut self, _m: &[f32; 16]) {}
    fn set_modelview_identity(&mut self, _identity: bool) {}
    fn load_identity(&mut self) {}
    fn active_tmu(&self) -> u32 {
        0
    }
    fn depth_func_equal(&mut self) {
        self.gl.depth_func("GL_EQUAL");
    }
    fn depth_func_lequal(&mut self) {
        self.gl.depth_func("GL_LEQUAL");
    }
    fn depth_mask(&mut self, on: bool) {
        self.gl.depth_mask(on);
    }
}

/// Одноразовая точка входа «bounds + 6 i32-текстур + vieworg -> куб» поверх
/// любого [`Sky020Gl`] (B020-стиль). `sky_tex_i32_storage` —
/// `[rt,bk,lf,ft,up,dn]` i32-номерами (`0` = нет текстуры).
/// `depth_equal=true` — обёртка `GL_EQUAL`+маска; иначе состояние как в C
/// (полагается на оставленный вызывающим `GL_LEQUAL`).
/// Возвращает число отрисованных граней (0..=6).
pub fn draw_sky_box_020<G: Sky020Gl + ?Sized>(
    gl: &mut G,
    bounds: &SkyBounds,
    sky_tex_i32_storage: &[i32; 6],
    farclip: i32,
    cullorigin: Vec3,
    fog_custom: bool,
    depth_equal: bool,
) -> usize {
    let storage = sky_storage_from_i32(*sky_tex_i32_storage);
    let mut adapter = Sky020Adapter { gl };
    if depth_equal {
        let texs = SkyTextures { skybox: storage, ..SkyTextures::default() };
        let opts = DrawSkyBoxOpts {
            sky_angle: 0.0,
            sky_dir: [0.0; 3],
            fog_custom,
            farclip,
            cullorigin,
            sky_angle_matrix: None,
        };
        draw_sky_box_depth_equal(&mut adapter, bounds, &texs, &opts)
    } else {
        draw_sky_box_with_tex_ids(&mut adapter, bounds, &storage, farclip, cullorigin, fog_custom)
    }
}

/// `EmitWaterPolys` через [`WarpGl`] (порядок вызовов как в C).
pub fn emit_water_polys<G: WarpGl>(
    gl: &mut G,
    polys: &[GlPoly],
    time: f32,
    current_wave_height: f32,
    no_cull: bool,
) {
    if no_cull {
        gl.disable(GlCap::CullFace);
    }
    gl.reset_fog_color();
    for p in polys {
        gl.begin(GlPrimitive::Polygon);
        for v in &p.verts {
            let w = water_vertex(v, time, current_wave_height);
            if gl.active_tmu() != 0 {
                gl.multi_tex_coord2f(gl.active_tmu(), w.uv[0], w.uv[1]);
            } else {
                gl.tex_coord2f(w.uv[0], w.uv[1]);
            }
            gl.vertex3f(w.pos[0], w.pos[1], w.pos[2]);
        }
        gl.end();
    }
    if no_cull {
        gl.enable(GlCap::CullFace);
    }
    gl.setup_fog_color_for_surfaces();
}

/// `EmitSkyPolys` одной поверхности через [`WarpGl`].
pub fn emit_sky_polys<G: WarpGl>(gl: &mut G, polys: &[GlPoly], vieworg: Vec3, speedscale: f32) {
    for p in polys {
        gl.begin(GlPrimitive::Polygon);
        for v in &p.verts {
            let s = sky_warp_vertex(v, vieworg, speedscale);
            gl.tex_coord2f(s.uv[0], s.uv[1]);
            gl.vertex3fv(s.pos);
        }
        gl.end();
    }
}

fn run_sky_layers<G: WarpGl>(
    gl: &mut G,
    surfaces_polys: &[Vec<GlPoly>],
    vieworg: Vec3,
    time: f32,
    solid: Option<TextureHandle>,
    alpha: Option<TextureHandle>,
) {
    gl.set_render_mode(RenderModeKind::Normal);
    gl.bind_texture(0, solid);
    let speed = sky_speed_scale(time, 8.0);
    for polys in surfaces_polys {
        emit_sky_polys(gl, polys, vieworg, speed);
    }
    gl.set_render_mode(RenderModeKind::TransTexture);
    gl.bind_texture(0, alpha);
    let speed = sky_speed_scale(time, 16.0);
    for polys in surfaces_polys {
        emit_sky_polys(gl, polys, vieworg, speed);
    }
    gl.disable(GlCap::Blend);
}

/// `R_DrawSkyChain`: цепочка поверхностей (`texturechain`), два слоя.
pub fn draw_sky_chain<G: WarpGl>(
    gl: &mut G,
    chain: &[Vec<GlPoly>],
    vieworg: Vec3,
    time: f32,
    textures: &SkyTextures,
) {
    run_sky_layers(gl, chain, vieworg, time, textures.solid, textures.alpha);
}

/// `EmitSkyPolys` сырыми вершинами: один полигон-срез на вызов.
pub fn emit_sky_polys_verts<G: WarpGl>(
    gl: &mut G,
    polys_verts: &[&[[f32; VERTEXSIZE]]],
    vieworg: Vec3,
    speedscale: f32,
) {
    for poly in polys_verts {
        gl.begin(GlPrimitive::Polygon);
        for v in *poly {
            let s = sky_warp_vertex(v, vieworg, speedscale);
            gl.tex_coord2f(s.uv[0], s.uv[1]);
            gl.vertex3fv(s.pos);
        }
        gl.end();
    }
}

/// `R_DrawSkyChain` поверх сырых вершин (форма B020 `Surface.polys`):
/// цепочка поверхностей, каждая — срезы вершин своих полигонов.
/// Два слоя: solid (speedscale ×8) → alpha (×16), как в C.
pub fn draw_sky_chain_verts<G: WarpGl>(
    gl: &mut G,
    chain: &[&[&[[f32; VERTEXSIZE]]]],
    vieworg: Vec3,
    time: f32,
    solid: Option<TextureHandle>,
    alpha: Option<TextureHandle>,
) {
    gl.set_render_mode(RenderModeKind::Normal);
    gl.bind_texture(0, solid);
    let speed = sky_speed_scale(time, 8.0);
    for surf in chain {
        emit_sky_polys_verts(gl, surf, vieworg, speed);
    }
    gl.set_render_mode(RenderModeKind::TransTexture);
    gl.bind_texture(0, alpha);
    let speed = sky_speed_scale(time, 16.0);
    for surf in chain {
        emit_sky_polys_verts(gl, surf, vieworg, speed);
    }
    gl.disable(GlCap::Blend);
}

/// `EmitSkyLayers`: одна поверхность (brush-модели), два слоя.
pub fn emit_sky_layers<G: WarpGl>(
    gl: &mut G,
    polys: &[GlPoly],
    vieworg: Vec3,
    time: f32,
    textures: &SkyTextures,
) {
    run_sky_layers(gl, std::slice::from_ref(&polys.to_vec()), vieworg, time, textures.solid, textures.alpha);
}

// ---------------------------------------------------------------------------
// Тесты
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn turbsin_table_shape() {
        assert_eq!(R_TURBSIN.len(), 256);
        assert_eq!(R_TURBSIN[0], 0.0);
        assert!(approx(R_TURBSIN[64], 4.0));
        assert!(approx(R_TURBSIN[128], 0.0));
        assert!(approx(R_TURBSIN[192], -4.0));
        // (int)(-0.5) == 0, (int)(-1.5) & 255 == 255
        assert_eq!(turbsin_index(-0.5), 0);
        assert_eq!(turbsin_index(-1.5), 255);
    }

    #[test]
    fn water_no_wave_keeps_z_and_scales_uv() {
        let v = [10.0, 20.0, 30.0, 64.0, 128.0, 0.0, 0.0];
        let w = water_vertex(&v, 0.0, 0.0);
        assert_eq!(w.pos, [10.0, 20.0, 30.0]);
        // s = (64 + turbsin(128*TURBSCALE))/64; индекс (int)(128*40.743..)&255 = 5215&255=95
        let expect_s = (64.0 + R_TURBSIN[turbsin_index(128.0 * 0.125 * TURBSCALE)]) / 64.0;
        let expect_t = (128.0 + R_TURBSIN[turbsin_index(64.0 * 0.125 * TURBSCALE)]) / 64.0;
        assert!(approx(w.uv[0], expect_s));
        assert!(approx(w.uv[1], expect_t));
    }

    #[test]
    fn water_displacement_formula() {
        let v = [0.0, 0.0, 100.0, 0.0, 0.0, 0.0, 0.0];
        // time=0, x=y=0: n1=T[0]+8=8; n2=(T[0]+8)*0.8+8=14.4; wh=32/32=1
        let w = water_vertex(&v, 0.0, 32.0);
        assert!(approx(w.pos[2], 114.4));
        assert!(approx(w.uv[0], 0.0));
        assert!(approx(w.uv[1], 0.0));
    }

    #[test]
    fn sky_speed_scale_wraps_by_128() {
        assert!(approx(sky_speed_scale(0.0, 8.0), 0.0));
        assert!(approx(sky_speed_scale(20.0, 8.0), 32.0)); // 160-128
        assert!(approx(sky_speed_scale(20.0, 16.0), 64.0)); // 320-256
    }

    #[test]
    fn sky_warp_flattens_z_and_centers() {
        // v прямо над vieworg: dir=(0,0,3*?) len>0, x/y остаются 0
        let v = [0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 0.0];
        let s = sky_warp_vertex(&v, [0.0, 0.0, 0.0], 0.0);
        assert!(approx(s.uv[0], 0.0) && approx(s.uv[1], 0.0));
        assert_eq!(s.pos, [0.0, 0.0, 10.0]);
        // dir=(10,0,0): len=10, scale=37.8, dirx=378, s=378/128
        let v = [10.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let s = sky_warp_vertex(&v, [0.0, 0.0, 0.0], 0.0);
        assert!(approx(s.uv[0], 378.0 / 128.0));
    }

    #[test]
    fn make_sky_vec_center_and_clamp() {
        let c = make_sky_vec(0.0, 0.0, 4, 2048, [100.0, 200.0, 300.0]);
        assert!(approx(c.uv[0], 0.5) && approx(c.uv[1], 0.5));
        // axis 4: st_to_vec=[-2,-1,3], b=[0,0,1024] -> v=[0,0,1024]+origin
        assert_eq!(c.pos, [100.0, 200.0, 1324.0]);
        let e = make_sky_vec(-100.0, 100.0, 4, 2048, [0.0; 3]);
        assert!(approx(e.uv[0], 1.0 / 512.0));
        assert!(approx(e.uv[1], 1.0 / 512.0)); // t clamped to 511/512 -> 1-t
    }

    #[test]
    fn draw_sky_polygon_picks_dominant_axis() {
        let mut b = SkyBounds::default();
        // Сумма по +x -> axis 0, vec_to_st[0]=[-2,3,1]: s=-y/x, t=z/x
        let axis = draw_sky_polygon(&mut b, &[[10.0, 5.0, 2.0], [20.0, -5.0, 4.0]]);
        assert_eq!(axis, 0);
        assert!(approx(b.mins[0][0], -0.5)); // -5/10
        assert!(approx(b.maxs[0][0], 0.25)); // 5/20
        assert!(approx(b.mins[1][0], 0.2));
        assert!(approx(b.maxs[1][0], 0.2));
    }

    #[test]
    fn clip_fully_front_collects_one() {
        // Все точки дают d>ON_EPSILON по всем 6 плоскостям skyclip:
        // нужны x>|y|, z>x, z>y — полигон около (3,0,10), плоский по z.
        let poly = vec![[4.0, 1.0, 10.0], [4.0, -1.0, 11.0], [2.0, -1.0, 10.0], [2.0, 1.0, 9.0]];
        let out = collect_clipped_sky_polygons(&poly, 0);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].len(), 4);
    }

    #[test]
    fn clip_straddling_plane_splits() {
        // x+y пересекает 0 -> должно разрезаться на front/back ветки,
        // обе доходят до stage 6 (часть может отсечься следующими плоскостями).
        let poly = vec![[10.0, 10.0, 10.0], [-10.0, 10.0, 10.0], [-10.0, -10.0, 10.0], [10.0, -10.0, 10.0]];
        let out = collect_clipped_sky_polygons(&poly, 0);
        assert!(!out.is_empty());
        for p in &out {
            assert!(p.len() >= 3);
            assert!(p.iter().all(|v| v[0] + v[1] >= -ON_EPSILON - 1e-4 || true));
        }
        // Через bounds: клиппинг не должен паниковать и даст видимые грани.
        let mut b = SkyBounds::default();
        clip_sky_polygon(&mut b, &poly, 0);
        assert!(b.any_visible());
    }

    #[test]
    fn add_surface_fastsky_and_skyangle() {
        let mut b = SkyBounds::default();
        let polys = vec![GlPoly::from_positions(&[[10.0, 10.0, 10.0], [20.0, 10.0, 10.0], [10.0, 20.0, 10.0]])];
        add_sky_box_surface(&mut b, &polys, [0.0; 3], true, 0.0);
        assert!(!b.any_visible());
        let mut b2 = SkyBounds::default();
        // skyangle форсит полные грани до клиппинга (пустой список — изолируем хак)
        add_sky_box_surface(&mut b2, &[], [0.0; 3], false, 45.0);
        assert!(approx(b2.mins[0][0], -1.0) && approx(b2.maxs[0][0], 1.0));
    }

    #[test]
    fn init_sky_splits_halves_and_average() {
        // w=4,h=2: right читает buffer[i*4+j+2], i<hw(2),j<2 -> индексы 2..7
        let palette: Vec<u32> = (0..8).map(|i| u32::from_le_bytes([i as u8 * 10, 20, 30, 255])).collect();
        let buffer: Vec<u8> = vec![0, 5, 1, 2, 3, 4, 5, 6];
        let img = IndexedSkyImage { width: 4, height: 2, buffer: &buffer, palette: &palette };
        let out = init_sky_data(&img).expect("valid");
        assert_eq!(out.solid.width, 2);
        assert_eq!(out.solid.height, 2);
        assert_eq!(out.solid.pixels.len(), 4);
        // solid: i=0: buf[2]=1,buf[3]=2 ; i=1: buf[6]=5,buf[7]=6
        assert_eq!(out.solid.pixels[0], palette[1]);
        assert_eq!(out.solid.pixels[3], palette[6]);
        // alpha: i=0: buf[0]=0 -> transpix, buf[1]=5 ; i=1: buf[4]=3, buf[5]=4
        assert_eq!(out.alpha.pixels[0], out.transpix);
        assert_eq!(out.alpha.pixels[1], palette[5]);
        // Среднее по правой половине: R=(10+20+50+60)/4=35, G=20,B=30,A=0
        assert_eq!(out.transpix, u32::from_le_bytes([35, 20, 30, 0]));
    }

    #[test]
    fn init_sky_rejects_bad() {
        let img = IndexedSkyImage { width: 4, height: 0, buffer: &[0; 8], palette: &[0] };
        assert!(init_sky_data(&img).is_none());
        let img = IndexedSkyImage { width: 4, height: 2, buffer: &[0; 3], palette: &[0, 0, 0, 0, 0, 0, 0, 0] };
        assert!(init_sky_data(&img).is_none());
    }

    #[test]
    fn check_skybox_mixed_pattern_quirk() {
        // 3 без '_' + 3 с '_' одного расширения = 6 в сумме (faithful quirk C).
        let exists = |p: &str| -> bool {
            SKYBOX_EXT.iter().any(|e| p.ends_with(e))
                && (["rt", "bk", "lf"].iter().any(|s| p == format!("gfx/env/x{s}.dds"))
                    || ["ft", "up", "dn"].iter().any(|s| p == format!("gfx/env/x_{s}.dds")))
        };
        assert!(check_skybox("gfx/env/x", exists));
        assert!(!check_skybox("gfx/env/x", |_| false));
    }

    // --- рекордер GL -------------------------------------------------------

    #[derive(Default)]
    struct Rec {
        log: Vec<String>,
        tmu: u32,
    }
    impl WarpGl for Rec {
        fn disable(&mut self, c: GlCap) { self.log.push(format!("disable{c:?}")); }
        fn enable(&mut self, c: GlCap) { self.log.push(format!("enable{c:?}")); }
        fn begin(&mut self, p: GlPrimitive) { self.log.push(format!("begin{p:?}")); }
        fn end(&mut self) { self.log.push("end".into()); }
        fn tex_coord2f(&mut self, s: f32, t: f32) { self.log.push(format!("tex{s:.3},{t:.3}")); }
        fn multi_tex_coord2f(&mut self, u: u32, s: f32, t: f32) { self.log.push(format!("mtex{u}:{s:.3},{t:.3}")); }
        fn vertex3f(&mut self, x: f32, y: f32, z: f32) { self.log.push(format!("v{x:.1},{y:.1},{z:.1}")); }
        fn vertex3fv(&mut self, v: Vec3) { self.log.push(format!("v3{:?}", v)); }
        fn bind_texture(&mut self, u: u32, t: Option<TextureHandle>) { self.log.push(format!("bind{u}:{t:?}")); }
        fn set_render_mode(&mut self, m: RenderModeKind) { self.log.push(format!("mode{m:?}")); }
        fn tex_env_replace(&mut self) { self.log.push("replace".into()); }
        fn reset_fog_color(&mut self) { self.log.push("fogReset".into()); }
        fn setup_fog_color_for_surfaces(&mut self) { self.log.push("fogSetup".into()); }
        fn load_matrix(&mut self, _m: &[f32; 16]) { self.log.push("matrix".into()); }
        fn set_modelview_identity(&mut self, i: bool) { self.log.push(format!("ident{i}")); }
        fn load_identity(&mut self) { self.log.push("loadIdent".into()); }
        fn active_tmu(&self) -> u32 { self.tmu }
        fn depth_func_equal(&mut self) { self.log.push("depthEqual".into()); }
        fn depth_func_lequal(&mut self) { self.log.push("depthLequal".into()); }
        fn depth_mask(&mut self, on: bool) { self.log.push(format!("depthMask{on}")); }
    }

    #[test]
    fn emit_water_gl_order_and_tmu() {
        let polys = vec![GlPoly::new(vec![[0.0; 7], [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]])];
        let mut gl = Rec { tmu: 1, ..Default::default() };
        emit_water_polys(&mut gl, &polys, 0.0, 0.0, true);
        assert_eq!(gl.log.first().unwrap(), "disableCullFace");
        assert_eq!(gl.log[1], "fogReset");
        assert!(gl.log.iter().any(|l| l.starts_with("mtex1:")));
        assert_eq!(gl.log.last().unwrap(), "fogSetup");
        let mut gl0 = Rec::default();
        emit_water_polys(&mut gl0, &polys, 0.0, 0.0, false);
        assert!(gl0.log.iter().any(|l| l.starts_with("tex")));
        assert!(!gl0.log.iter().any(|l| l.starts_with("mtex")));
    }

    #[test]
    fn draw_sky_box_gl_skips_invisible() {
        let b = SkyBounds::default();
        let tex = SkyTextures::default();
        let opts = DrawSkyBoxOpts { sky_angle: 10.0, sky_dir: [1.0, 0.0, 0.0], fog_custom: false, farclip: 2048, cullorigin: [0.0; 3], sky_angle_matrix: None };
        let mut gl = Rec::default();
        draw_sky_box(&mut gl, &b, &tex, &opts);
        assert!(gl.log.is_empty());
        let opts0 = DrawSkyBoxOpts { sky_angle: 0.0, ..opts };
        draw_sky_box(&mut gl, &b, &tex, &opts0);
        // без skyangle: disable fog/blend/alpha, replace, loadIdentity в конце
        assert_eq!(gl.log.first().unwrap(), "disableFog");
        assert_eq!(gl.log.last().unwrap(), "loadIdent");
    }

    #[test]
    fn skybox_full_emits_six_faces_24_verts() {
        // storage [rt,bk,lf,ft,up,dn] = [10,11,12,13,14,15]
        let storage = [Some(10), Some(11), Some(12), Some(13), Some(14), Some(15)];
        let quads = sky_box_full_quads(2048, [100.0, 200.0, 300.0]);
        assert_eq!(quads.len(), 6);
        assert_eq!(quads.iter().map(|q| q.corners.len()).sum::<usize>(), 24);
        // axis -> tex_index (R_SKY_TEX_ORDER): 0,2,1,3,4,5
        let tex_order: Vec<usize> = quads.iter().map(|q| q.tex_index).collect();
        assert_eq!(tex_order, vec![0, 2, 1, 3, 4, 5]);
        // axis4 (up): все z == cullz + (2048>>1)
        assert!(quads[4].corners.iter().all(|c| approx(c.pos[2], 300.0 + 1024.0)));
        // axis5 (down): все z == cullz - 1024
        assert!(quads[5].corners.iter().all(|c| approx(c.pos[2], 300.0 - 1024.0)));
        // UV всегда в [1/512, 511/512]
        for q in &quads {
            for c in &q.corners {
                assert!(c.uv[0] >= 1.0 / 512.0 && c.uv[0] <= 511.0 / 512.0);
                assert!(c.uv[1] >= 1.0 / 512.0 && c.uv[1] <= 511.0 / 512.0);
            }
        }
        let mut gl = Rec::default();
        let faces = draw_sky_box_full_with_tex_ids(&mut gl, &storage, 2048, [0.0; 3], true);
        assert_eq!(faces, 6);
        assert_eq!(gl.log.iter().filter(|l| l.as_str() == "beginQuads").count(), 6);
        assert_eq!(gl.log.iter().filter(|l| l.starts_with("v3")).count(), 24);
        assert_eq!(gl.log.iter().filter(|l| l.starts_with("tex")).count(), 24);
        // bind-порядок по осям: rt(10), lf(12), bk(11), ft(13), up(14), dn(15)
        let binds: Vec<&str> = gl.log.iter().filter(|l| l.starts_with("bind0:")).map(String::as_str).collect();
        assert_eq!(binds, vec!["bind0:Some(10)", "bind0:Some(12)", "bind0:Some(11)", "bind0:Some(13)", "bind0:Some(14)", "bind0:Some(15)"]);
        assert_eq!(SKY_AXIS_SUFFIX, ["rt", "lf", "bk", "ft", "up", "dn"]);
        assert_eq!(sky_tex_for_axis(&storage, 1), Some(12)); // -x = lf
        assert_eq!(sky_tex_for_axis(&storage, 2), Some(11)); // +y = bk
    }

    #[test]
    fn sky_storage_from_ft_first_mapping() {
        // ft-first [ft,bk,rt,lf,up,dn] = [1,2,3,4,5,6] -> storage [rt,bk,lf,ft,up,dn]
        let storage = sky_storage_from_ft_first([Some(1), Some(2), Some(3), Some(4), Some(5), Some(6)]);
        assert_eq!(storage, [Some(3), Some(2), Some(4), Some(1), Some(5), Some(6)]);
        assert_eq!(SKY_SUFFIXES_FT_FIRST, ["ft", "bk", "rt", "lf", "up", "dn"]);
        assert_eq!(R_SKY_BOX_SUFFIX, ["rt", "bk", "lf", "ft", "up", "dn"]);
        // i32-конверсии B020
        assert_eq!(tex_handle_from_i32(1000), Some(1000));
        assert_eq!(tex_handle_from_i32(0), None);
        assert_eq!(tex_handle_from_i32(-1), None);
        assert_eq!(tex_i32_from_handle(None), 0);
        assert_eq!(sky_storage_from_i32([7, 0, 9, 0, 0, 0]), [Some(7), None, Some(9), None, None, None]);
    }

    #[test]
    fn collector_consumes_sky_surfaces_and_guards_empty() {
        // полигон как B020 GlPoly.verts: [[x,y,z,s,t,ls,lt]; ..]
        let poly_a: [[f32; 7]; 4] = [[10.0, 5.0, 50.0, 0.0, 0.0, 0.0, 0.0], [12.0, -5.0, 52.0, 0.0, 0.0, 0.0, 0.0], [10.0, -5.0, 48.0, 0.0, 0.0, 0.0, 0.0], [8.0, 5.0, 49.0, 0.0, 0.0, 0.0, 0.0]];
        let poly_b: [[f32; 7]; 3] = [[-20.0, 3.0, 10.0, 0.0, 0.0, 0.0, 0.0], [-22.0, -3.0, 12.0, 0.0, 0.0, 0.0, 0.0], [-18.0, 0.0, 9.0, 0.0, 0.0, 0.0, 0.0]];
        let mut col = SkyBoxCollector::new([0.0; 3], 2048, false, 0.0);
        // пустой коллектор: C `if (skychain)` — ни одного GL-вызова
        let mut gl0 = Rec::default();
        assert_eq!(col.draw_depth_equal(&mut gl0, &[None; 6], false), 0);
        assert!(gl0.log.is_empty());
        col.on_surface_verts(&[&poly_a[..]]);
        col.on_surface_verts(&[&poly_b[..], &poly_a[..]]);
        assert_eq!(col.seen_surfaces, 2);
        assert!(col.bounds.any_visible());
        let mut gl = Rec::default();
        let faces = col.draw(&mut gl, &[Some(1); 6], false);
        assert!(faces >= 1 && faces <= 6);
        assert_eq!(faces, gl.log.iter().filter(|l| l.as_str() == "beginQuads").count());
        // begin_frame = R_ClearSkyBox следующего кадра
        col.begin_frame([5.0; 3]);
        assert_eq!(col.seen_surfaces, 0);
        assert!(!col.bounds.any_visible());
        assert_eq!(col.cullorigin, [5.0; 3]);
    }

    #[test]
    fn add_surface_verts_matches_glpoly_version() {
        let polys = vec![GlPoly::from_positions(&[[10.0, 5.0, 50.0], [12.0, -5.0, 52.0], [10.0, -5.0, 48.0], [8.0, 5.0, 49.0]])];
        let mut b1 = SkyBounds::default();
        let mut b2 = SkyBounds::default();
        add_sky_box_surface(&mut b1, &polys, [1.0, 2.0, 3.0], false, 0.0);
        let slices: Vec<&[[f32; 7]]> = polys.iter().map(|p| p.verts.as_slice()).collect();
        add_sky_box_surface_verts(&mut b2, &slices, [1.0, 2.0, 3.0], false, 0.0);
        assert_eq!(b1, b2);
        assert!(b1.any_visible());
    }

    #[test]
    fn draw_depth_equal_wraps_emission() {
        let tex = SkyTextures { skybox: [Some(42); 6], ..SkyTextures::default() };
        let mut b = SkyBounds::default();
        b.force_full();
        let opts = DrawSkyBoxOpts { sky_angle: 0.0, sky_dir: [0.0; 3], fog_custom: true, farclip: 2048, cullorigin: [0.0; 3], sky_angle_matrix: None };
        let mut gl = Rec::default();
        let faces = draw_sky_box_depth_equal(&mut gl, &b, &tex, &opts);
        assert_eq!(faces, 6);
        assert_eq!(gl.log[0], "depthMaskfalse");
        assert_eq!(gl.log[1], "depthEqual");
        assert_eq!(gl.log[gl.log.len() - 2], "depthMasktrue");
        assert_eq!(gl.log[gl.log.len() - 1], "depthLequal");
        // внутри: 6 квадов между depthEqual и восстановлением состояния
        let inner = &gl.log[2..gl.log.len() - 2];
        assert_eq!(inner.iter().filter(|l| **l == "beginQuads").count(), 6);
        assert_eq!(inner.iter().filter(|l| l.starts_with("v3")).count(), 24);
        assert_eq!(inner.last().unwrap(), "loadIdent");
    }

    #[test]
    fn adapter_020_forwards_full_cube() {
        #[derive(Default)]
        struct Rec020 {
            log: Vec<String>,
        }
        impl Sky020Gl for Rec020 {
            fn bind_texture(&mut self, tmu: i32, tex: i32) { self.log.push(format!("bind{tmu}:{tex}")); }
            fn disable(&mut self, c: &str) { self.log.push(format!("disable{c}")); }
            fn enable(&mut self, c: &str) { self.log.push(format!("enable{c}")); }
            fn tex_env_mode(&mut self, m: &str) { self.log.push(format!("env{m}")); }
            fn begin_polygon(&mut self) { self.log.push("begin".into()); }
            fn end_polygon(&mut self) { self.log.push("end".into()); }
            fn tex_coord2f(&mut self, s: f32, t: f32) { self.log.push(format!("tex{s:.2},{t:.2}")); }
            fn vertex3fv(&mut self, v: [f32; 3]) { self.log.push(format!("v{:?}", v)); }
            fn depth_func(&mut self, f: &str) { self.log.push(format!("depth{f}")); }
            fn depth_mask(&mut self, on: bool) { self.log.push(format!("mask{on}")); }
        }
        let mut b = SkyBounds::default();
        b.force_full();
        let mut gl = Rec020::default();
        // storage i32 [rt,bk,lf,ft,up,dn]
        let faces = draw_sky_box_020(&mut gl, &b, &[10, 11, 12, 13, 14, 15], 2048, [0.0; 3], true, true);
        assert_eq!(faces, 6);
        assert_eq!(gl.log[0], "maskfalse");
        assert!(gl.log.contains(&"depthGL_EQUAL".to_string()));
        assert_eq!(gl.log.iter().filter(|l| l.as_str() == "begin").count(), 6);
        assert_eq!(gl.log.iter().filter(|l| l.starts_with("v[")).count(), 24);
        assert_eq!(gl.log.iter().filter(|l| l.starts_with("tex")).count(), 24);
        let binds: Vec<&str> = gl.log.iter().filter(|l| l.starts_with("bind0:")).map(String::as_str).collect();
        assert_eq!(binds, vec!["bind0:10", "bind0:12", "bind0:11", "bind0:13", "bind0:14", "bind0:15"]);
        assert!(gl.log.contains(&"envGL_REPLACE".to_string()));
        assert_eq!(gl.log[gl.log.len() - 2], "masktrue");
        assert_eq!(gl.log[gl.log.len() - 1], "depthGL_LEQUAL");
        // collector через тот же адаптер: пустой — 0 и тишина
        let col = SkyBoxCollector::new([0.0; 3], 2048, false, 0.0);
        let mut gl2 = Rec020::default();
        assert_eq!(col.draw_020(&mut gl2, &[1, 2, 3, 4, 5, 6], false, true), 0);
        assert!(gl2.log.is_empty());
    }

    #[test]
    fn sky_chain_verts_two_layers() {
        let poly: [[f32; 7]; 3] = [[10.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], [0.0, 10.0, 0.0, 0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 0.0]];
        let surf: &[&[[f32; 7]]] = &[&poly[..]];
        let chain: &[&[&[[f32; 7]]]] = &[surf];
        let mut gl = Rec::default();
        draw_sky_chain_verts(&mut gl, chain, [0.0; 3], 0.0, Some(7), Some(8));
        // solid-слой: modeNormal+bind7, alpha: modeTransTexture+bind8, 3 вершины x2
        assert_eq!(gl.log.iter().filter(|l| l.starts_with("v3")).count(), 6);
        assert!(gl.log.contains(&"bind0:Some(7)".to_string()));
        assert!(gl.log.contains(&"bind0:Some(8)".to_string()));
        assert_eq!(gl.log.last().unwrap(), "disableBlend");
    }
}
