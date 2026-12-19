//! Порт `engine/client/gl_rlight.c` — dynamic and static lights (Xash3D).
//!
//! PASS 1: логика света (анимация lightstyle, маркировка поверхностей,
//! рекурсивный поиск точки в BSP + выборка из лайтмапа, добавление
//! динамических источников в `R_LightForPoint`, направление света)
//! реализована реально. GL-вызовов в исходном файле нет; движковые сервисы
//! (cvar'ы, таблица гаммы, `R_CullSphere`, расширенный player-trace) —
//! за трейтом [`LightHost`] (см. SUMMARY.md, раздел NEEDS).
//!
//! Минимальные типы помечены `dedup: <header>` — в настоящем движке они
//! должны совпасть с общими определениями, здесь — локальные копии.

// ---------------------------------------------------------------------------
// Константы (dedup)
// ---------------------------------------------------------------------------

/// dedup: common/protocol.h — dynamic lights (rendered per one frame)
pub const MAX_DLIGHTS: usize = 32;
/// dedup: common/protocol.h — entity only point lights
pub const MAX_ELIGHTS: usize = 64;
/// dedup: common/protocol.h — a byte limit, don't modify
pub const MAX_LIGHTSTYLES: usize = 256;
/// dedup: common/com_model.h
pub const MAXLIGHTMAPS: usize = 4;
/// dedup: common/bspfile.h `SURF_DRAWSKY = BIT(2)`
pub const SURF_DRAWSKY: i32 = 1 << 2;
/// dedup: common/bspfile.h `SURF_DRAWTURB = BIT(4)`
pub const SURF_DRAWTURB: i32 = 1 << 4;
/// dedup: common/const.h
pub const SOLID_BSP: i32 = 4;
/// dedup: индекс углов GoldSrc (mathlib.h): angles[PITCH/YAW/ROLL]
pub const PITCH: usize = 0;
pub const YAW: usize = 1;
pub const ROLL: usize = 2;

// ---------------------------------------------------------------------------
// Vec3 (dedup: канонический xtypes::{Vec3, vec3_t})
// ---------------------------------------------------------------------------

pub use xtypes::{Vec3, vec3_t};

/// Legacy-семантика прежнего локального `Index` (`_ => &z`): любой `i >= 2`
/// возвращает `z` без panic; канонический `Index` паникует вне `0..=2`.
/// В проде файловый код wrap не использует (только ограждённые `0..=2`:
/// `plane_diff` при `typ < 3`, `angles[PITCH/YAW/ROLL]`), поэтому helper
/// сохранён локально лишь для теста, проверявшего `a[99] == z`.
pub fn vec3_at_or_z(v: Vec3, i: usize) -> f32 {
    match i {
        0 => v.x,
        1 => v.y,
        _ => v.z,
    }
}

// ---------------------------------------------------------------------------
// dedup-типы из общих заголовков движка
// ---------------------------------------------------------------------------

/// dedup: common/const.h `color24`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Color24 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color24 {
    pub const WHITE: Color24 = Color24 { r: 255, g: 255, b: 255 };
    pub const BLACK: Color24 = Color24 { r: 0, g: 0, b: 0 };
    pub const fn new(r: u8, g: u8, b: u8) -> Color24 {
        Color24 { r, g, b }
    }
}

/// dedup: common/dlight.h `dlight_t`
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dlight {
    pub origin: Vec3,
    pub radius: f32,
    pub color: Color24,
    pub die: f32,
    pub decay: f32,
    pub minlight: f32,
    pub key: i32,
    pub dark: bool,
}

impl Default for Dlight {
    fn default() -> Dlight {
        Dlight {
            origin: Vec3::ZERO,
            radius: 0.0,
            color: Color24::BLACK,
            die: 0.0,
            decay: 0.0,
            minlight: 0.0,
            key: 0,
            dark: false,
        }
    }
}

/// dedup: common/lightstyle.h `lightstyle_t` (`pattern`/`value` здесь не
/// используются — только `map/length/interp/time`, как читает gl_rlight.c).
#[derive(Debug, Clone, PartialEq)]
pub struct LightStyle {
    pub pattern: [u8; 256],
    pub map: [f32; 256],
    pub length: i32,
    pub value: f32,
    pub interp: bool,
    pub time: f32,
}

impl Default for LightStyle {
    fn default() -> LightStyle {
        LightStyle {
            pattern: [0; 256],
            map: [0.0; 256],
            length: 0,
            value: 0.0,
            interp: false,
            time: 0.0,
        }
    }
}

/// dedup: common/com_model.h `mplane_t` (signbits/pad не нужны этому файлу).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    pub normal: Vec3,
    pub dist: f32,
    pub typ: u8,
}

impl Default for Plane {
    fn default() -> Plane {
        Plane { normal: Vec3::ZERO, dist: 0.0, typ: 0 }
    }
}

/// dedup: common/com_model.h `mtexinfo_t` — только `vecs` (единственное
/// поле, читаемое gl_rlight.c); `vecs[i]` — [s|t xyz, offset].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TexInfo {
    pub vecs: [[f32; 4]; 2],
}

/// dedup: common/com_model.h `msurface_t` — минимальный состав под этот файл.
#[derive(Debug, Clone, PartialEq)]
pub struct MSurface {
    pub flags: i32,
    pub texturemins: [i16; 2],
    pub extents: [i16; 2],
    pub texinfo: TexInfo,
    pub dlightframe: i32,
    pub dlightbits: u32,
    pub styles: [u8; MAXLIGHTMAPS],
    /// C: `color24 *samples` (NULL = пустой Vec); все лайтмапы подряд.
    pub samples: Vec<Color24>,
}

impl Default for MSurface {
    fn default() -> MSurface {
        MSurface {
            flags: 0,
            texturemins: [0, 0],
            extents: [0, 0],
            texinfo: TexInfo::default(),
            dlightframe: 0,
            dlightbits: 0,
            styles: [255; MAXLIGHTMAPS],
            samples: Vec::new(),
        }
    }
}

/// dedup: common/com_model.h `mextrasurf_t` — только mins/maxs.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ExtraSurf {
    pub mins: Vec3,
    pub maxs: Vec3,
}

/// dedup: common/com_model.h `mnode_t`. Дети — индексы в `Model::nodes`;
/// отрицательный = лист/пусто (в C листья объединены с узлами через union,
/// `contents < 0`). `firstsurface`/`numsurfaces` — диапазон в surfaces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MNode {
    pub contents: i32,
    pub plane: Plane,
    pub children: [i32; 2],
    pub firstsurface: usize,
    pub numsurfaces: usize,
}

impl Default for MNode {
    fn default() -> MNode {
        MNode {
            contents: 0,
            plane: Plane::default(),
            children: [-1, -1],
            firstsurface: 0,
            numsurfaces: 0,
        }
    }
}

/// dedup: common/com_model.h `model_t` — минимальный состав: арены
/// nodes/surfaces/extras (extras параллельны surfaces, как `SURF_INFO`),
/// `root` = `nodes` (index 0-йнод в C — `model->nodes`), hull0 для
/// расширенного трейса в `R_LightForPoint`.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub nodes: Vec<MNode>,
    pub surfaces: Vec<MSurface>,
    pub extras: Vec<ExtraSurf>,
    pub root: i32,
    pub has_lightdata: bool,
    pub is_brush: bool,
    /// dedup: `model->hulls[0].firstclipnode`
    pub hull0_firstclipnode: usize,
    /// dedup: `model->hulls[0].clip_mins`
    pub hull0_clip_mins: Vec3,
}

impl Default for Model {
    fn default() -> Model {
        Model {
            nodes: Vec::new(),
            surfaces: Vec::new(),
            extras: Vec::new(),
            root: -1,
            has_lightdata: false,
            is_brush: false,
            hull0_firstclipnode: 0,
            hull0_clip_mins: Vec3::ZERO,
        }
    }
}

/// dedup: подмножество `physent_t` для [`r_light_trace_filter`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PhysEnt {
    pub solid: i32,
    pub info: u32,
}

// ---------------------------------------------------------------------------
// Хелперы mathlib (dedup: engine/common/mathlib.{c,h}, matrixlib.c)
// ---------------------------------------------------------------------------

/// dedup: `bound(min, x, max)` из mathlib.h.
pub fn bound_f32(min: f32, x: f32, max: f32) -> f32 {
    if x < min {
        min
    } else if x > max {
        max
    } else {
        x
    }
}

/// dedup: `#define PlaneDiff(point,plane)` (mathlib.h):
/// `((type<3 ? point[type] : dot(point,normal)) - dist)`.
pub fn plane_diff(point: Vec3, plane: &Plane) -> f32 {
    let d = if plane.typ < 3 {
        point[plane.typ as usize]
    } else {
        point.dot(plane.normal)
    };
    d - plane.dist
}

/// dedup: `BoundsAndSphereIntersect` (mathlib.c) — дословно.
pub fn bounds_and_sphere_intersect(mins: Vec3, maxs: Vec3, origin: Vec3, radius: f32) -> bool {
    if mins.x > origin.x + radius || mins.y > origin.y + radius || mins.z > origin.z + radius {
        return false;
    }
    if maxs.x < origin.x - radius || maxs.y < origin.y - radius || maxs.z < origin.z - radius {
        return false;
    }
    true
}

fn wrap_index(v: i32, len: i32) -> usize {
    debug_assert!(len > 0);
    v.rem_euclid(len) as usize
}

/// dedup: `Matrix4x4_CreateFromEntity` (engine/common/matrixlib.c),
/// все четыре ветки (roll / pitch / yaw / else) дословно.
pub fn matrix_create_from_entity(angles: Vec3, origin: Vec3, scale: f32) -> [[f32; 4]; 4] {
    const DEG: f32 = std::f32::consts::TAU / 360.0;
    let (sy, cy) = (angles[YAW] * DEG).sin_cos();
    let mut out = [[0.0f32; 4]; 4];
    if angles[ROLL] != 0.0 {
        let (sp, cp) = (angles[PITCH] * DEG).sin_cos();
        let (sr, cr) = (angles[ROLL] * DEG).sin_cos();
        out[0] = [(cp * cy) * scale, (sr * sp * cy - cr * sy) * scale, (cr * sp * cy + sr * sy) * scale, origin.x];
        out[1] = [(cp * sy) * scale, (sr * sp * sy + cr * cy) * scale, (cr * sp * sy - sr * cy) * scale, origin.y];
        out[2] = [(-sp) * scale, (sr * cp) * scale, (cr * cp) * scale, origin.z];
    } else if angles[PITCH] != 0.0 {
        let (sp, cp) = (angles[PITCH] * DEG).sin_cos();
        out[0] = [(cp * cy) * scale, (-sy) * scale, (sp * cy) * scale, origin.x];
        out[1] = [(cp * sy) * scale, cy * scale, (sp * sy) * scale, origin.y];
        out[2] = [(-sp) * scale, 0.0, cp * scale, origin.z];
    } else if angles[YAW] != 0.0 {
        out[0] = [cy * scale, (-sy) * scale, 0.0, origin.x];
        out[1] = [sy * scale, cy * scale, 0.0, origin.y];
        out[2] = [0.0, 0.0, scale, origin.z];
    } else {
        out[0] = [scale, 0.0, 0.0, origin.x];
        out[1] = [0.0, scale, 0.0, origin.y];
        out[2] = [0.0, 0.0, scale, origin.z];
    }
    out[3] = [0.0, 0.0, 0.0, 1.0];
    out
}

/// dedup: `Matrix4x4_VectorITransform` (matrixlib.c) — дословно.
pub fn matrix_vector_itransform(m: &[[f32; 4]; 4], v: Vec3) -> Vec3 {
    let dir = Vec3::new(v.x - m[0][3], v.y - m[1][3], v.z - m[2][3]);
    Vec3::new(
        dir.x * m[0][0] + dir.y * m[1][0] + dir.z * m[2][0],
        dir.x * m[0][1] + dir.y * m[1][1] + dir.z * m[2][1],
        dir.x * m[0][2] + dir.y * m[1][2] + dir.z * m[2][2],
    )
}

// ---------------------------------------------------------------------------
// Состояние (RI / tr — подмножество gl_local.h) и хост движка
// ---------------------------------------------------------------------------

/// Подмножество `refdef_t` / `RI` / `tr`, нужное этому файлу, плюс
/// function-static состояние C (`r_pointColor`, `r_lightSpot`).
#[derive(Debug, Clone, PartialEq)]
pub struct RlightState {
    /// RI.lightstylevalue[i] — value 0..65536
    pub lightstylevalue: [i32; MAX_LIGHTSTYLES],
    /// RI.lightcache[i]
    pub lightcache: [f32; MAX_LIGHTSTYLES],
    /// static uint r_pointColor[3]
    pub point_color: [u32; 3],
    /// static vec3_t r_lightSpot
    pub light_spot: Vec3,
    /// tr.dlightframecount
    pub dlightframecount: i32,
    /// tr.framecount
    pub framecount: i32,
}

impl Default for RlightState {
    fn default() -> RlightState {
        RlightState {
            lightstylevalue: [0; MAX_LIGHTSTYLES],
            lightcache: [0.0; MAX_LIGHTSTYLES],
            point_color: [0; 3],
            light_spot: Vec3::ZERO,
            dlightframecount: 0,
            framecount: 0,
        }
    }
}

/// Результат расширенного трейса (`CL_PlayerTraceExt` +
/// `CL_GetEntityByIndex`): сущность-земля, под которую надо пересчитать
/// стартовую/концевую точки. Трансформацию (hull offset + матрица) делает
/// сам [`r_light_for_point`], как в C.
pub struct GroundHit<'a> {
    pub model: &'a Model,
    /// `&pmodel->nodes[pmodel->hulls[0].firstclipnode]`
    pub root: i32,
    pub clip_mins: Vec3,
    pub origin: Vec3,
    pub angles: Vec3,
}

/// Движковые сервисы, которых нет внутри gl_rlight.c: cvar'ы, гамма-таблица
/// (`TextureToTexGamma`, gamma.c), `R_CullSphere` (фрустум GL-рендера) и
/// расширенный trace (`CL_SetTraceHull`/`CL_PlayerTraceExt` с фильтром
/// [`r_light_trace_filter`], внутри адаптера). GL-вызовов в самом файле нет.
pub trait LightHost {
    /// cvar `r_lighting_modulate`
    fn lighting_modulate(&self) -> f32;
    /// cvar `gl_overbright`
    fn gl_overbright(&self) -> i32;
    /// cvar `r_vbo`
    fn r_vbo(&self) -> i32;
    /// cvar `r_fullbright`
    fn r_fullbright(&self) -> i32;
    /// cvar `cl_lightstyle_lerping`
    fn cl_lightstyle_lerping(&self) -> i32;
    /// cvar `r_lighting_extended`
    fn r_lighting_extended(&self) -> i32;
    /// cvar `r_lighting_ambient`
    fn r_lighting_ambient(&self) -> f32;
    /// cvar `r_dynamic`
    fn r_dynamic(&self) -> i32;
    /// `TextureToTexGamma` (gamma.c): texgammatable[b]
    fn texture_to_tex_gamma(&self, b: u8) -> u8;
    /// `R_CullSphere(origin, radius, flags)` — true = отсечь.
    fn cull_sphere(&self, origin: Vec3, radius: f32, flags: i32) -> bool;
    /// `cl.refdef.movevars` -> (skycolor_r,g,b); None = movevars нет.
    fn movevars_skycolor(&self) -> Option<(u8, u8, u8)>;
    /// Расширенный проход `R_LightForPoint`: `CL_SetTraceHull(2)` +
    /// `CL_PlayerTraceExt(start,end,PM_STUDIO_IGNORE,R_LightTraceFilter)` +
    /// сущность по индексу; `startsolid||allsolid` -> None; сущность без
    /// brush-модели тоже отфильтровывает вызывающий код (проверка
    /// `is_brush`), как в C.
    fn player_trace_ground(&self, start: Vec3, end: Vec3) -> Option<GroundHit<'_>> {
        let _ = (start, end);
        None
    }
}

// ---------------------------------------------------------------------------
// R_AnimateLight
// ---------------------------------------------------------------------------

/// `R_AnimateLight` (gl_rlight.c:38). `styles` — `cl.lightstyles[256]`;
/// advance времени — только когда `!paused && frametime <= 0.1` и не
/// fullbright/без lightdata (порядок проверок сохранён).
#[allow(clippy::too_many_arguments)]
pub fn r_animate_light<H: LightHost>(
    state: &mut RlightState,
    host: &H,
    styles: &mut [LightStyle],
    draw_world: bool,
    worldmodel_present: bool,
    worldmodel_has_lightdata: bool,
    paused: bool,
    frametime: f32,
) {
    if !draw_world || !worldmodel_present {
        return;
    }

    let mut scale = host.lighting_modulate();
    let overbright = host.gl_overbright();
    if overbright == 2 {
        scale /= 1.6;
    } else if host.r_vbo() != 0 && overbright != 0 {
        scale /= 1.5;
    }
    let fullbright = host.r_fullbright() != 0;
    let lerping = host.cl_lightstyle_lerping() != 0;
    let n = styles.len().min(MAX_LIGHTSTYLES);

    for i in 0..n {
        if fullbright || !worldmodel_has_lightdata {
            state.lightstylevalue[i] = 256 * 256;
            state.lightcache[i] = 3.0;
            continue;
        }
        let ls = &mut styles[i];
        if !paused && frametime <= 0.1 {
            ls.time += frametime;
        }
        let t10 = ls.time * 10.0;
        let flight = t10.floor() as i32;
        let clight = t10.ceil() as i32;
        let lerpfrac = t10 - flight as f32;
        let backlerp = 1.0 - lerpfrac;

        if ls.length == 0 {
            state.lightstylevalue[i] = (256.0 * scale) as i32;
            state.lightcache[i] = 3.0 * scale;
            continue;
        } else if ls.length == 1 {
            state.lightstylevalue[i] = (ls.map[0] * 22.0 * scale) as i32;
            state.lightcache[i] = (ls.map[0] / 12.0) * 3.0 * scale;
            continue;
        } else if !ls.interp || !lerping {
            let v = ls.map[wrap_index(flight, ls.length)];
            state.lightstylevalue[i] = (v * 22.0 * scale) as i32;
            state.lightcache[i] = (v / 12.0) * 3.0 * scale;
            continue;
        }

        // interpolate animating light; в C `k` — int, map (float) режется trunc'ом
        let k = ls.map[wrap_index(flight, ls.length)] as i32;
        let mut l = (k as f32 * 22.0) * backlerp;
        let mut c = (k as f32 / 12.0) * backlerp;
        let k = ls.map[wrap_index(clight, ls.length)] as i32;
        l += (k as f32 * 22.0) * lerpfrac;
        c += (k as f32 / 12.0) * lerpfrac;

        state.lightstylevalue[i] = ((l as i32) as f32 * scale) as i32;
        state.lightcache[i] = c * 3.0 * scale;
    }
}

// ---------------------------------------------------------------------------
// R_MarkLights / R_PushDlights / счётчики
// ---------------------------------------------------------------------------

/// `R_MarkLights` (gl_rlight.c:115). Рекурсия по арене узлов; поля узла
/// копируем до мутации surfaces (в C это указатели на одну модель).
pub fn r_mark_lights(model: &mut Model, light: &Dlight, bit: u32, node: i32, framecount: i32) {
    if node < 0 {
        return;
    }
    let node = match model.nodes.get(node as usize) {
        Some(n) => *n,
        None => return,
    };
    if node.contents < 0 {
        return;
    }

    let dist = plane_diff(light.origin, &node.plane);
    if dist > light.radius {
        r_mark_lights(model, light, bit, node.children[0], framecount);
        return;
    }
    if dist < -light.radius {
        r_mark_lights(model, light, bit, node.children[1], framecount);
        return;
    }

    let end = node.firstsurface + node.numsurfaces;
    for idx in node.firstsurface..end {
        let (mins, maxs) = match model.extras.get(idx) {
            Some(e) => (e.mins, e.maxs),
            None => continue,
        };
        if !bounds_and_sphere_intersect(mins, maxs, light.origin, light.radius) {
            continue;
        }
        if let Some(surf) = model.surfaces.get_mut(idx) {
            if surf.dlightframe != framecount {
                surf.dlightbits = 0;
                surf.dlightframe = framecount;
            }
            surf.dlightbits |= bit;
        }
    }

    r_mark_lights(model, light, bit, node.children[0], framecount);
    r_mark_lights(model, light, bit, node.children[1], framecount);
}

/// `R_PushDlights` (gl_rlight.c:164): framecount -> dlightframecount,
/// живые (die >= time, radius != 0) и не отсечённые фрустумом источники
/// маркируют модель мира. `R_CullSphere(..., 15)` — за хостом.
pub fn r_push_dlights<H: LightHost>(
    state: &mut RlightState,
    host: &H,
    model: &mut Model,
    dlights: &[Dlight],
    time: f32,
) {
    state.dlightframecount = state.framecount;
    let framecount = state.dlightframecount;
    let root = model.root;
    for (i, l) in dlights.iter().take(MAX_DLIGHTS).enumerate() {
        if l.die < time || l.radius == 0.0 {
            continue;
        }
        if host.cull_sphere(l.origin, l.radius, 15) {
            continue;
        }
        r_mark_lights(model, l, 1u32 << i, root, framecount);
    }
}

/// `R_CountDlights` (gl_rlight.c:192).
pub fn r_count_dlights(dlights: &[Dlight], time: f32) -> i32 {
    let mut num = 0;
    for l in dlights.iter().take(MAX_DLIGHTS) {
        if l.die < time || l.radius == 0.0 {
            continue;
        }
        num += 1;
    }
    num
}

/// `R_CountSurfaceDlights` (gl_rlight.c:213).
pub fn r_count_surface_dlights(surf: &MSurface) -> i32 {
    let mut num = 0;
    for i in 0..MAX_DLIGHTS {
        if surf.dlightbits & (1u32 << i) == 0 {
            continue;
        }
        num += 1;
    }
    num
}

// ---------------------------------------------------------------------------
// Ambient lighting: R_RecursiveLightPoint / R_LightTraceFilter / R_LightForPoint
// ---------------------------------------------------------------------------

/// `R_RecursiveLightPoint` (gl_rlight.c:243). `lm_sample_size` — рантаймовая
/// `world.lm_sample_size` (default 16, BSP31 — 8). Суммирует в
/// `state.point_color` (= static `r_pointColor`), точку попадания — в
/// `state.light_spot` (= `r_lightSpot`).
pub fn r_recursive_light_point<H: LightHost>(
    state: &mut RlightState,
    host: &H,
    model: &Model,
    node_idx: i32,
    start: Vec3,
    end: Vec3,
    lm_sample_size: i32,
) -> bool {
    if node_idx < 0 {
        return false;
    }
    let node = match model.nodes.get(node_idx as usize) {
        Some(n) => *n,
        None => return false,
    };
    if node.contents < 0 {
        return false;
    }

    let front = plane_diff(start, &node.plane);
    let back = plane_diff(end, &node.plane);
    let side = if front < 0.0 { 1usize } else { 0usize };

    if (back < 0.0) == (front < 0.0) {
        return r_recursive_light_point(state, host, model, node.children[side], start, end, lm_sample_size);
    }

    let frac = front / (front - back);
    let mid = start.lerp(end, frac);

    if r_recursive_light_point(state, host, model, node.children[side], start, mid, lm_sample_size) {
        return true;
    }
    if (back < 0.0) == (front < 0.0) {
        return false;
    }

    state.light_spot = mid;

    let end_surf = node.firstsurface + node.numsurfaces;
    for idx in node.firstsurface..end_surf {
        let surf = match model.surfaces.get(idx) {
            Some(s) => s,
            None => break,
        };
        if surf.flags & (SURF_DRAWSKY | SURF_DRAWTURB) != 0 {
            continue;
        }
        let v0 = surf.texinfo.vecs[0];
        let v1 = surf.texinfo.vecs[1];
        let s_f = mid.x * v0[0] + mid.y * v0[1] + mid.z * v0[2] + v0[3] - surf.texturemins[0] as f32;
        let t_f = mid.x * v1[0] + mid.y * v1[1] + mid.z * v1[2] + v1[3] - surf.texturemins[1] as f32;

        if s_f < 0.0 || s_f > surf.extents[0] as f32 || t_f < 0.0 || t_f > surf.extents[1] as f32 {
            continue;
        }

        // в C: float `/= LM_SAMPLE_SIZE`, индекс — trunc при использовании
        let s = (s_f / lm_sample_size as f32) as i32;
        let t = (t_f / lm_sample_size as f32) as i32;

        if surf.samples.is_empty() {
            return true;
        }

        state.point_color = [0; 3];
        let w = surf.extents[0] as i32 / lm_sample_size + 1;
        let h = surf.extents[1] as i32 / lm_sample_size + 1;
        let size = w * h;
        let base = t * w + s;

        return r_recursive_light_point_sum(state, host, surf, base, size);
    }

    r_recursive_light_point(state, host, model, node.children[1 - side], mid, end, lm_sample_size)
}

fn r_recursive_light_point_sum<H: LightHost>(
    state: &mut RlightState,
    host: &H,
    surf: &MSurface,
    base: i32,
    size: i32,
) -> bool {
    for map in 0..MAXLIGHTMAPS {
        let style = surf.styles[map];
        if style == 255 {
            break;
        }
        let scale = state.lightstylevalue[style as usize] as u32;
        let lm_idx = base + map as i32 * size;
        if lm_idx < 0 {
            continue;
        }
        if let Some(lm) = surf.samples.get(lm_idx as usize) {
            state.point_color[0] = state.point_color[0].wrapping_add((host.texture_to_tex_gamma(lm.r) as u32).wrapping_mul(scale));
            state.point_color[1] = state.point_color[1].wrapping_add((host.texture_to_tex_gamma(lm.g) as u32).wrapping_mul(scale));
            state.point_color[2] = state.point_color[2].wrapping_add((host.texture_to_tex_gamma(lm.b) as u32).wrapping_mul(scale));
        }
    }
    true
}

/// `R_LightTraceFilter` (gl_rlight.c:321): 1 = игнорировать сущность.
pub fn r_light_trace_filter(pe: Option<&PhysEnt>) -> i32 {
    match pe {
        None => 1,
        Some(p) if p.solid != SOLID_BSP || p.info == 0 => 1,
        Some(_) => 0,
    }
}

/// `R_LightForPoint` (gl_rlight.c:334). `world_size_z` = `world.size[2]`;
/// goto-второй-проход повторён циклом (extended только в первом проходе).
/// Динамический свет добавляется только из `cl_dlights` (не elights) с
/// линейным фейдом `1 - dist/(dl.radius + radius)`; в C прибавление идёт
/// через uint-аккумулятор (float->uint trunc на каждой прибавке), затем
/// `255/f`-нормализация по максимуму канала — повторено.
#[allow(clippy::too_many_arguments)]
pub fn r_light_for_point<H: LightHost>(
    state: &mut RlightState,
    host: &H,
    world: Option<&Model>,
    dlights: &[Dlight],
    time: f32,
    lm_sample_size: i32,
    world_size_z: f32,
    point: Vec3,
    out: &mut Color24,
    inv_light: bool,
    use_ambient: bool,
    radius: f32,
) {
    let sky = match host.movevars_skycolor() {
        None => {
            *out = Color24::WHITE;
            return;
        }
        Some(s) => s,
    };
    let world_model = match world {
        Some(m) if m.has_lightdata => m,
        _ => {
            out.r = host.texture_to_tex_gamma(sky.0);
            out.g = host.texture_to_tex_gamma(sky.1);
            out.b = host.texture_to_tex_gamma(sky.2);
            return;
        }
    };

    let mut secondpass = false;
    'get_light: loop {
        let mut start = point;
        let mut end = point;
        if inv_light {
            start.z -= 64.0;
            end.z += world_size_z;
        } else {
            start.z += 64.0;
            end.z -= world_size_z;
        }

        let mut active_model: &Model = world_model;
        let mut active_root: i32 = world_model.root;

        if host.r_lighting_extended() != 0 && !secondpass {
            if let Some(g) = host.player_trace_ground(start, end) {
                if g.model.is_brush {
                    // VectorSubtract(clip_mins, vec3_origin, offset); VectorAdd(offset, origin, offset)
                    let offset = g.clip_mins + g.origin;
                    let mut start_l = start - offset;
                    let mut end_l = end - offset;
                    if !g.angles.is_null() {
                        let matrix = matrix_create_from_entity(g.angles, offset, 1.0);
                        start_l = matrix_vector_itransform(&matrix, start);
                        end_l = matrix_vector_itransform(&matrix, end);
                    }
                    start = start_l;
                    end = end_l;
                    active_model = g.model;
                    active_root = g.root;
                }
            }
        }

        state.point_color = [0; 3];
        if r_recursive_light_point(state, host, active_model, active_root, start, end, lm_sample_size) {
            out.r = ((state.point_color[0] >> 7).min(255)) as u8;
            out.g = ((state.point_color[1] >> 7).min(255)) as u8;
            out.b = ((state.point_color[2] >> 7).min(255)) as u8;
        } else {
            let mut ambient = bound_f32(0.1, host.r_lighting_ambient(), 1.0);
            if !use_ambient {
                ambient = 0.0;
            }
            out.r = (255.0 * ambient) as u8;
            out.g = (255.0 * ambient) as u8;
            out.b = (255.0 * ambient) as u8;
        }

        if out.r == 0 && out.g == 0 && out.b == 0 && !secondpass {
            secondpass = true;
            continue 'get_light;
        }
        break;
    }

    // add dynamic lights
    if radius != 0.0 && host.r_dynamic() != 0 {
        state.point_color = [0; 3];
        let mut total = 0;
        for dl in dlights.iter().take(MAX_DLIGHTS) {
            if dl.die < time || dl.radius == 0.0 {
                continue;
            }
            let dir = dl.origin - point;
            let dist = dir.length();
            if dist == 0.0 || dist > dl.radius + radius {
                continue;
            }
            let add = 1.0 - (dist / (dl.radius + radius));
            state.point_color[0] = state.point_color[0].wrapping_add((host.texture_to_tex_gamma(dl.color.r) as f32 * add) as u32);
            state.point_color[1] = state.point_color[1].wrapping_add((host.texture_to_tex_gamma(dl.color.g) as f32 * add) as u32);
            state.point_color[2] = state.point_color[2].wrapping_add((host.texture_to_tex_gamma(dl.color.b) as f32 * add) as u32);
            total += 1;
        }

        if total != 0 {
            state.point_color[0] = state.point_color[0].wrapping_add(out.r as u32);
            state.point_color[1] = state.point_color[1].wrapping_add(out.g as u32);
            state.point_color[2] = state.point_color[2].wrapping_add(out.b as u32);

            let f = (state.point_color[0] as f32)
                .max(state.point_color[1] as f32)
                .max(state.point_color[2] as f32);
            if f > 1.0 {
                let s = 255.0 / f;
                state.point_color[0] = (state.point_color[0] as f32 * s) as u32;
                state.point_color[1] = (state.point_color[1] as f32 * s) as u32;
                state.point_color[2] = (state.point_color[2] as f32 * s) as u32;
            }

            out.r = state.point_color[0] as u8;
            out.g = state.point_color[1] as u8;
            out.b = state.point_color[2] as u8;
        }
    }
}

/// `R_GetLightSpot` (gl_rlight.c:497) — вызывать после `R_LightForPoint`.
pub fn r_get_light_spot(state: &RlightState) -> Vec3 {
    state.light_spot
}

/// `R_LightDir` (gl_rlight.c:507): сумма направлений на источники из
/// cl_dlights и cl_elights (без взвешивания по дистанции — как в C);
/// нормализованный результат только если сумма не нулевая, иначе
/// `light_dir` не трогается.
pub fn r_light_dir<H: LightHost>(
    host: &H,
    dlights: &[Dlight],
    elights: &[Dlight],
    time: f32,
    origin: Vec3,
    light_dir: &mut Vec3,
    radius: f32,
) {
    let mut local = Vec3::ZERO;
    if radius > 0.0 && host.r_dynamic() != 0 {
        for dl in dlights.iter().take(MAX_DLIGHTS) {
            if dl.die < time || dl.radius == 0.0 {
                continue;
            }
            let dir = dl.origin - origin;
            let dist = dir.length();
            if dist == 0.0 || dist > dl.radius + radius {
                continue;
            }
            local = local + dir;
        }
        for dl in elights.iter().take(MAX_ELIGHTS) {
            if dl.die < time || dl.radius == 0.0 {
                continue;
            }
            let dir = dl.origin - origin;
            let dist = dir.length();
            if dist == 0.0 || dist > dl.radius + radius {
                continue;
            }
            local = local + dir;
        }
        if !local.is_null() {
            *light_dir = local.normalized();
        }
    }
}

// ---------------------------------------------------------------------------
// Тесты
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone)]
    struct TestHost {
        modulate: f32,
        overbright: i32,
        vbo: i32,
        fullbright: i32,
        lerping: i32,
        extended: i32,
        ambient: f32,
        dynamic: i32,
        cull: bool,
        sky: Option<(u8, u8, u8)>,
    }

    impl Default for TestHost {
        fn default() -> Self {
            TestHost {
                modulate: 1.0,
                overbright: 0,
                vbo: 0,
                fullbright: 0,
                lerping: 1,
                extended: 0,
                ambient: 0.5,
                dynamic: 1,
                cull: false,
                sky: Some((10, 20, 30)),
            }
        }
    }

    impl LightHost for TestHost {
        fn lighting_modulate(&self) -> f32 { self.modulate }
        fn gl_overbright(&self) -> i32 { self.overbright }
        fn r_vbo(&self) -> i32 { self.vbo }
        fn r_fullbright(&self) -> i32 { self.fullbright }
        fn cl_lightstyle_lerping(&self) -> i32 { self.lerping }
        fn r_lighting_extended(&self) -> i32 { self.extended }
        fn r_lighting_ambient(&self) -> f32 { self.ambient }
        fn r_dynamic(&self) -> i32 { self.dynamic }
        fn texture_to_tex_gamma(&self, b: u8) -> u8 { b }
        fn cull_sphere(&self, _origin: Vec3, _radius: f32, _flags: i32) -> bool { self.cull }
        fn movevars_skycolor(&self) -> Option<(u8, u8, u8)> { self.sky }
    }

    fn dlight(origin: Vec3, radius: f32, die: f32, color: Color24) -> Dlight {
        Dlight { origin, radius, die, color, decay: 0.0, minlight: 0.0, key: 0, dark: false }
    }

    fn approx(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-5, "{a} != {b}");
    }

    #[test]
    fn vec3_default_and_derive_containers() {
        assert_eq!(Vec3::default(), Vec3::ZERO);
        assert_eq!(Vec3::default(), Vec3::new(0.0, 0.0, 0.0));
        let e = ExtraSurf::default();
        assert_eq!(e.mins, Vec3::ZERO);
        assert_eq!(e.maxs, Vec3::ZERO);
    }

    #[test]
    fn vec3_ops() {
        let a = Vec3::new(1.0, 2.0, 3.0);
        let b = Vec3::new(4.0, 5.0, 6.0);
        assert_eq!(a + b, Vec3::new(5.0, 7.0, 9.0));
        assert_eq!(b - a, Vec3::new(3.0, 3.0, 3.0));
        assert_eq!(a * 2.0, Vec3::new(2.0, 4.0, 6.0));
        approx(a.dot(b), 32.0);
        approx(Vec3::new(3.0, 4.0, 0.0).length(), 5.0);
        assert!(Vec3::ZERO.is_null());
        assert!(!a.is_null());
        assert_eq!(Vec3::ZERO.normalized(), Vec3::ZERO);
        approx(Vec3::new(3.0, 4.0, 0.0).normalized().length(), 1.0);
        assert_eq!(a.lerp(b, 0.5), Vec3::new(2.5, 3.5, 4.5));
        assert_eq!(a[0], 1.0);
        assert_eq!(a[1], 2.0);
        assert_eq!(a[2], 3.0);
        // канонический Index паникует вне 0..=2; legacy-wrap — только helper
        assert_eq!(vec3_at_or_z(a, 99), 3.0);
    }

    #[test]
    fn helpers_plane_bounds_matrix() {
        let plane = Plane { normal: Vec3::new(0.0, 0.0, 1.0), dist: 5.0, typ: 3 };
        approx(plane_diff(Vec3::new(0.0, 0.0, 10.0), &plane), 5.0);
        let axial = Plane { normal: Vec3::new(1.0, 0.0, 0.0), dist: 2.0, typ: 0 };
        approx(plane_diff(Vec3::new(7.0, 9.0, 9.0), &axial), 5.0);
        approx(bound_f32(0.1, 0.0, 1.0), 0.1);
        approx(bound_f32(0.1, 2.0, 1.0), 1.0);
        assert!(bounds_and_sphere_intersect(
            Vec3::new(-5.0, -5.0, -5.0), Vec3::new(5.0, 5.0, 5.0), Vec3::ZERO, 1.0));
        assert!(!bounds_and_sphere_intersect(
            Vec3::new(10.0, 0.0, 0.0), Vec3::new(20.0, 1.0, 1.0), Vec3::ZERO, 1.0));
        let m = matrix_create_from_entity(Vec3::ZERO, Vec3::new(10.0, 20.0, 30.0), 2.0);
        assert_eq!(m[0], [2.0, 0.0, 0.0, 10.0]);
        assert_eq!(m[1], [0.0, 2.0, 0.0, 20.0]);
        assert_eq!(m[2], [0.0, 0.0, 2.0, 30.0]);
        assert_eq!(m[3], [0.0, 0.0, 0.0, 1.0]);
        let yaw = matrix_create_from_entity(Vec3::new(0.0, 90.0, 0.0), Vec3::ZERO, 1.0);
        approx(yaw[0][0], 0.0);
        approx(yaw[0][1], -1.0);
        approx(yaw[1][0], 1.0);
        approx(yaw[1][1], 0.0);
    }

    #[test]
    fn animate_light_early_return_and_fullbright() {
        let host = TestHost::default();
        let mut state = RlightState::default();
        let mut styles = vec![LightStyle::default(); 4];
        r_animate_light(&mut state, &host, &mut styles, false, true, true, false, 0.05);
        assert_eq!(state.lightstylevalue[0], 0);

        let host_fb = TestHost { fullbright: 1, ..TestHost::default() };
        r_animate_light(&mut state, &host_fb, &mut styles, true, true, true, false, 0.05);
        assert_eq!(state.lightstylevalue[0], 256 * 256);
        approx(state.lightcache[0], 3.0);

        // нет lightdata — тоже fullbright-ветка
        let mut state2 = RlightState::default();
        r_animate_light(&mut state2, &host, &mut styles, true, true, false, false, 0.05);
        assert_eq!(state2.lightstylevalue[1], 256 * 256);
    }

    #[test]
    fn animate_light_lengths_and_overbright() {
        let host = TestHost::default();
        let mut state = RlightState::default();
        let mut styles = vec![LightStyle::default(); 4];
        // length == 0: 256*scale / 3*scale
        r_animate_light(&mut state, &host, &mut styles, true, true, true, true, 0.0);
        assert_eq!(state.lightstylevalue[0], 256);
        approx(state.lightcache[0], 3.0);

        // length == 1: map=12 -> 12*22=264, (12/12)*3=3
        styles[1].length = 1;
        styles[1].map[0] = 12.0;
        r_animate_light(&mut state, &host, &mut styles, true, true, true, true, 0.0);
        assert_eq!(state.lightstylevalue[1], 264);
        approx(state.lightcache[1], 3.0);

        // overbright == 2: scale /= 1.6 (modulate 1.6 -> 1.0)
        let host_ob = TestHost { modulate: 1.6, overbright: 2, ..TestHost::default() };
        let mut state3 = RlightState::default();
        r_animate_light(&mut state3, &host_ob, &mut styles, true, true, true, true, 0.0);
        assert_eq!(state3.lightstylevalue[0], 256);

        // r_vbo && overbright: scale /= 1.5 (modulate 3.0 -> 2.0)
        let host_vbo = TestHost { modulate: 3.0, overbright: 1, vbo: 1, ..TestHost::default() };
        let mut state4 = RlightState::default();
        r_animate_light(&mut state4, &host_vbo, &mut styles, true, true, true, true, 0.0);
        assert_eq!(state4.lightstylevalue[0], 512);
    }

    #[test]
    fn animate_light_interp_and_time_advance() {
        let host = TestHost::default();
        let mut state = RlightState::default();
        let mut styles = vec![LightStyle::default(); 2];
        styles[0].length = 2;
        styles[0].interp = true;
        styles[0].map[0] = 0.0;
        styles[0].map[1] = 12.0;
        styles[0].time = 0.05; // t*10=0.5, paused -> не двигаем
        r_animate_light(&mut state, &host, &mut styles, true, true, true, true, 0.05);
        approx(styles[0].time, 0.05);
        assert_eq!(state.lightstylevalue[0], 132);
        approx(state.lightcache[0], 1.5);

        // без паузы и frametime<=0.1 время продвигается
        styles[0].time = 0.0;
        r_animate_light(&mut state, &host, &mut styles, true, true, true, false, 0.05);
        approx(styles[0].time, 0.05);

        // frametime>0.1 — не продвигается
        styles[0].time = 0.0;
        r_animate_light(&mut state, &host, &mut styles, true, true, true, false, 0.2);
        approx(styles[0].time, 0.0);
    }

    #[test]
    fn count_dlights_filters_dead_and_zero_radius() {
        let time = 10.0;
        let lights = vec![
            dlight(Vec3::ZERO, 100.0, 20.0, Color24::WHITE), // жив
            dlight(Vec3::ZERO, 100.0, 5.0, Color24::WHITE),  // die < time
            dlight(Vec3::ZERO, 0.0, 20.0, Color24::WHITE),   // radius 0
            dlight(Vec3::ZERO, 100.0, 10.0, Color24::WHITE), // die == time — жив (>=)
        ];
        assert_eq!(r_count_dlights(&lights, time), 2);
        let mut surf = MSurface::default();
        surf.dlightbits = 0b1011;
        assert_eq!(r_count_surface_dlights(&surf), 3);
        surf.dlightbits = 0;
        assert_eq!(r_count_surface_dlights(&surf), 0);
    }

    #[test]
    fn trace_filter_cases() {
        assert_eq!(r_light_trace_filter(None), 1);
        assert_eq!(r_light_trace_filter(Some(&PhysEnt { solid: SOLID_BSP, info: 1 })), 0);
        assert_eq!(r_light_trace_filter(Some(&PhysEnt { solid: 1, info: 1 })), 1);
        assert_eq!(r_light_trace_filter(Some(&PhysEnt { solid: SOLID_BSP, info: 0 })), 1);
    }

    fn one_node_model() -> Model {
        let mut model = Model::default();
        model.root = 0;
        model.has_lightdata = true;
        model.is_brush = true;
        model.nodes.push(MNode {
            contents: 0,
            plane: Plane { normal: Vec3::new(1.0, 0.0, 0.0), dist: 0.0, typ: 3 },
            children: [-1, -1],
            firstsurface: 0,
            numsurfaces: 1,
        });
        model.surfaces.push(MSurface::default());
        model.extras.push(ExtraSurf {
            mins: Vec3::new(-5.0, -5.0, -5.0),
            maxs: Vec3::new(5.0, 5.0, 5.0),
        });
        model
    }

    #[test]
    fn mark_lights_marks_intersecting_surface_with_frame_reset() {
        let mut model = one_node_model();
        model.surfaces[0].dlightframe = 999;
        model.surfaces[0].dlightbits = 0xFFFF;
        let light = dlight(Vec3::ZERO, 10.0, 20.0, Color24::WHITE);
        r_mark_lights(&mut model, &light, 1 << 3, 0, 7);
        // другой кадр -> сброс битов, затем текущий бит
        assert_eq!(model.surfaces[0].dlightframe, 7);
        assert_eq!(model.surfaces[0].dlightbits, 1 << 3);
        // тот же кадр -> OR без сброса
        r_mark_lights(&mut model, &light, 1 << 1, 0, 7);
        assert_eq!(model.surfaces[0].dlightbits, (1 << 3) | (1 << 1));
    }

    #[test]
    fn mark_lights_plane_rejects_far_side() {
        let mut model = one_node_model();
        let light = dlight(Vec3::new(100.0, 0.0, 0.0), 10.0, 20.0, Color24::WHITE);
        r_mark_lights(&mut model, &light, 1, 0, 7);
        assert_eq!(model.surfaces[0].dlightbits, 0);
    }

    #[test]
    fn push_dlights_sets_frame_and_respects_cull() {
        let mut state = RlightState::default();
        state.framecount = 42;
        let mut model = one_node_model();
        let lights = vec![dlight(Vec3::ZERO, 10.0, 20.0, Color24::WHITE)];

        let host_cull = TestHost { cull: true, ..TestHost::default() };
        r_push_dlights(&mut state, &host_cull, &mut model, &lights, 10.0);
        assert_eq!(state.dlightframecount, 42);
        assert_eq!(model.surfaces[0].dlightbits, 0);

        let host = TestHost::default();
        r_push_dlights(&mut state, &host, &mut model, &lights, 10.0);
        assert_eq!(model.surfaces[0].dlightbits, 1);
        assert_eq!(model.surfaces[0].dlightframe, 42);

        // мёртвый источник не маркирует
        r_push_dlights(&mut state, &host, &mut model, &lights, 99.0);
        assert_eq!(model.surfaces[0].dlightbits, 1);
    }

    #[test]
    fn light_dir_sums_dlights_and_elights() {
        let host = TestHost::default();
        let dlights = vec![dlight(Vec3::new(10.0, 0.0, 0.0), 100.0, 20.0, Color24::WHITE)];
        let elights = vec![
            dlight(Vec3::new(0.0, 10.0, 0.0), 100.0, 20.0, Color24::WHITE),
            dlight(Vec3::new(0.0, 0.0, 999.0), 100.0, 1.0, Color24::WHITE), // мёртв
        ];
        let mut dir = Vec3::new(9.0, 9.0, 9.0);
        r_light_dir(&host, &dlights, &elights, 10.0, Vec3::ZERO, &mut dir, 5.0);
        let s = (0.5f32).sqrt();
        approx(dir.x, s);
        approx(dir.y, s);
        approx(dir.z, 0.0);

        // radius==0 -> не трогаем
        let mut untouched = Vec3::new(1.0, 2.0, 3.0);
        r_light_dir(&host, &dlights, &elights, 10.0, Vec3::ZERO, &mut untouched, 0.0);
        assert_eq!(untouched, Vec3::new(1.0, 2.0, 3.0));

        // r_dynamic==0 -> не трогаем
        let host_off = TestHost { dynamic: 0, ..TestHost::default() };
        r_light_dir(&host_off, &dlights, &elights, 10.0, Vec3::ZERO, &mut untouched, 5.0);
        assert_eq!(untouched, Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn light_for_point_no_movevars_white_and_no_lightdata_sky() {
        let mut state = RlightState::default();
        let mut out = Color24::new(1, 2, 3);
        let host_none = TestHost { sky: None, ..TestHost::default() };
        r_light_for_point(&mut state, &host_none, None, &[], 0.0, 16, 100.0, Vec3::ZERO, &mut out, false, true, 0.0);
        assert_eq!(out, Color24::WHITE);

        r_light_for_point(&mut state, &TestHost::default(), None, &[], 0.0, 16, 100.0, Vec3::ZERO, &mut out, false, true, 0.0);
        assert_eq!(out, Color24::new(10, 20, 30));
    }

    #[test]
    fn light_for_point_ambient_fallback() {
        let mut state = RlightState::default();
        let mut model = Model::default();
        model.has_lightdata = true;
        model.root = -1;
        let mut out = Color24::BLACK;
        r_light_for_point(&mut state, &TestHost::default(), Some(&model), &[], 0.0, 16, 100.0, Vec3::ZERO, &mut out, false, true, 0.0);
        assert_eq!(out, Color24::new(127, 127, 127)); // 255*0.5 trunc

        r_light_for_point(&mut state, &TestHost::default(), Some(&model), &[], 0.0, 16, 100.0, Vec3::ZERO, &mut out, false, false, 0.0);
        assert_eq!(out, Color24::BLACK);
    }

    fn lightmap_model() -> Model {
        let mut model = Model::default();
        model.has_lightdata = true;
        model.is_brush = true;
        model.root = 0;
        model.nodes.push(MNode {
            contents: 0,
            plane: Plane { normal: Vec3::new(0.0, 0.0, 1.0), dist: 0.0, typ: 3 },
            children: [-1, -1],
            firstsurface: 0,
            numsurfaces: 1,
        });
        let mut surf = MSurface::default();
        surf.texinfo.vecs = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]];
        surf.texturemins = [0, 0];
        surf.extents = [16, 16];
        surf.styles = [0, 255, 255, 255];
        surf.samples = vec![Color24::new(255, 128, 64); 4];
        model.surfaces.push(surf);
        model.extras.push(ExtraSurf::default());
        model
    }

    #[test]
    fn recursive_light_point_samples_lightmap() {
        let host = TestHost::default();
        let mut state = RlightState::default();
        state.lightstylevalue[0] = 256;
        let model = lightmap_model();
        let hit = r_recursive_light_point(
            &mut state, &host, &model, 0,
            Vec3::new(0.0, 0.0, 10.0), Vec3::new(0.0, 0.0, -10.0), 16,
        );
        assert!(hit);
        assert_eq!(r_get_light_spot(&state), Vec3::ZERO);
        // gamma*scale по формуле C (без двойного прибавления r)
        assert_eq!(state.point_color, [255 * 256, 128 * 256, 64 * 256]);
    }

    #[test]
    fn light_for_point_hits_lightmap_and_adds_dynamic() {
        let host = TestHost::default();
        let mut state = RlightState::default();
        state.lightstylevalue[0] = 256;
        let model = lightmap_model();
        let mut out = Color24::BLACK;
        r_light_for_point(&mut state, &host, Some(&model), &[], 0.0, 16, 100.0, Vec3::ZERO, &mut out, false, true, 0.0);
        // (65280>>7).min(255)=255, (32768>>7).min(255)=255, (16384>>7)=128
        assert_eq!(out, Color24::new(255, 255, 128));

        // динамический красный источник поверх ambient-fallback (пустой мир)
        let mut empty = Model::default();
        empty.has_lightdata = true;
        empty.root = -1;
        let lights = vec![dlight(Vec3::new(3.0, 0.0, 0.0), 7.0, 20.0, Color24::new(255, 0, 0))];
        r_light_for_point(&mut state, &host, Some(&empty), &lights, 10.0, 16, 100.0, Vec3::ZERO, &mut out, false, false, 7.0);
        assert_eq!(out, Color24::new(255, 0, 0));
    }
}
