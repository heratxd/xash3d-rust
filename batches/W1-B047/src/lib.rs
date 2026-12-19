//! Порт `xash3d/engine/common/pm_trace.c` (647 строк) — pmove player trace.
//!
//! Что портировано дословно (f32, порядок операций как в C-макросах mathlib.h):
//! box-hull (`PM_InitBoxHull`/`PM_HullForBox`/`Pmove_Init`), `PM_HullPointContents`,
//! выбор BSP-hull с liquid-override и offset (`PM_HullForBsp`),
//! рекурсивный трейс по клип-дереву (`PM_RecursiveHullCheck`, включая
//! `DIST_EPSILON`-сдвиг кроспоинта и откат `frac -= 0.1f` у солида),
//! `PM_PlayerTraceExt` (фильтры, studio hitboxes, rotated BSP через матрицу,
//! `ENGINE_TRANSFORM_TRACE_AABB`), `PM_TestPlayerPosition`.
//!
//! Отличия владения (не семантика): C-статики `pm_boxplanes/pm_boxclipnodes/pm_boxhull`
//! и указатели `hull_t*` заменены на owned [`Hull`] (каждый `hull_for_box` —
//! свежий экземпляр; в C глобальный hull перезаписывается каждым вызовом и
//! используется немедленно). `Sys_Error` при битом номере узла -> `panic!`.
//! `ASSERTNAN` в C пустой без `DEBUGNAN` — здесь no-op, но `IS_NAN` в откате
//! воспроизведён бит-в-бит (`bits & nanmask == nanmask`, ловит и Inf).
//!
//! Внешние зависимости мира/BSP изолированы в трейтах [`PmWorld`] (studio hulls,
//! hitgroup-таблица, custom clip, feature flag) — см. `SUMMARY.md`, секция NEEDS.

#![forbid(unsafe_code)]

// ============================ константы (C) ============================

/// C: `CONTENTS_NONE` (world.h) — «no custom contents specified».
pub const CONTENTS_NONE: i32 = 0;
/// C: `CONTENTS_EMPTY` (const.h).
pub const CONTENTS_EMPTY: i32 = -1;
/// C: `CONTENTS_SOLID` (const.h).
pub const CONTENTS_SOLID: i32 = -2;
/// C: `CONTENTS_WATER` (const.h).
pub const CONTENTS_WATER: i32 = -3;
/// C: `CONTENTS_SLIME` (const.h).
pub const CONTENTS_SLIME: i32 = -4;
/// C: `CONTENTS_LAVA` (const.h).
pub const CONTENTS_LAVA: i32 = -5;
/// C: `CONTENTS_SKY` (const.h).
pub const CONTENTS_SKY: i32 = -6;

/// C: `DIST_EPSILON` (mod_local.h) = 1/32 — сдвиг кроспоинта на ближнюю сторону.
pub const DIST_EPSILON: f32 = 1.0f32 / 32.0f32;

/// C: `PM_STUDIO_IGNORE` (pm_defs.h) — skip studio models.
pub const PM_STUDIO_IGNORE: i32 = 0x0000_0001;
/// C: `PM_STUDIO_BOX` (pm_defs.h) — боксы для не-комплексных студио даже в traceline.
pub const PM_STUDIO_BOX: i32 = 0x0000_0002;
/// C: `PM_GLASS_IGNORE` (pm_defs.h) — игнорировать `rendermode != kRenderNormal`.
pub const PM_GLASS_IGNORE: i32 = 0x0000_0004;
/// C: `PM_WORLD_ONLY` (pm_defs.h) — трейсить только world (physent[0]).
pub const PM_WORLD_ONLY: i32 = 0x0000_0008;
/// C: `PM_CUSTOM_IGNORE` (pm_defs.h) — игнорировать `SOLID_CUSTOM`.
pub const PM_CUSTOM_IGNORE: i32 = 0x0000_0010;

/// C: `SOLID_NOT` (const.h).
pub const SOLID_NOT: i32 = 0;
/// C: `SOLID_TRIGGER` (const.h).
pub const SOLID_TRIGGER: i32 = 1;
/// C: `SOLID_BBOX` (const.h).
pub const SOLID_BBOX: i32 = 2;
/// C: `SOLID_SLIDEBOX` (const.h).
pub const SOLID_SLIDEBOX: i32 = 3;
/// C: `SOLID_BSP` (const.h).
pub const SOLID_BSP: i32 = 4;
/// C: `SOLID_CUSTOM` (const.h) — внешние callback'и трейса.
pub const SOLID_CUSTOM: i32 = 5;

/// C: `MODEL_LIQUID` (mod_local.h) = `BIT(2)` — у модели только point hull.
pub const MODEL_LIQUID: i32 = 1 << 2;
/// C: `STUDIO_TRACE_HITBOX` (studio.h) — всегда хитбокс-трейс вместо бокса.
pub const STUDIO_TRACE_HITBOX: i32 = 0x0200;
/// C: `kRenderNormal` (const.h, enum rendermode, первое значение).
pub const K_RENDER_NORMAL: i32 = 0;
/// C: `ENGINE_TRANSFORM_TRACE_AABB` (engine_features.h) = `1<<3`.
pub const ENGINE_TRANSFORM_TRACE_AABB: i32 = 1 << 3;

/// C: `mod_studio` (com_model.h modtype_t = 3).
pub const MOD_STUDIO: i32 = 3;

/// C: `M_PI2` (mathlib.h) — `(float)6.28318530717958647692`, для `Matrix4x4_CreateFromEntity`.
/// Ближайший f32 к 2π — то же значение, что `f32::consts::TAU`.
const M_PI2: f32 = std::f32::consts::TAU;

// ============================ базовые типы (DEDUP wave1F: canonical xtypes) ============================

// DEDUP wave1F: канонический `Vec3{x,y,z: f32}` `#[repr(C)]` (12 B) из xtypes —
// идентичен локальному struct (те же поля/`const fn new`/`const ZERO`, те же
// `Index`/`IndexMut`; `from_array`/`to_array`/`From<[f32;3]>` канона локально
// не было); локальные struct/impl удалены → `pub use xtypes::Vec3;`.
// Методы сверх канона (`dot`/`sub`/`add`/`scale`/`negated`/`lerp`/`is_null` —
// C-макросы mathlib.h) сохранены как extension-trait [`Vec3Ext`]: inherent-impl
// на чужой (канонический) тип в этом крейте невозможен. Операции повторяют
// C-макросы: порядок и f32-арифметика как есть.
pub use xtypes::Vec3;

/// Extension-методы канонического [`Vec3`] поверх xtypes (C-макросы mathlib.h).
#[allow(clippy::should_implement_trait)] // sub/add — имена C-макросов VectorSubtract/VectorAdd
pub trait Vec3Ext: Copy {
    /// C: `DotProduct(x,y)` = `x0*y0 + x1*y1 + x2*y2` (левоассоциированно).
    fn dot(self, o: Vec3) -> f32;
    /// C: `VectorSubtract(a,b,out)`.
    fn sub(self, o: Vec3) -> Vec3;
    /// C: `VectorAdd(a,b,out)`.
    fn add(self, o: Vec3) -> Vec3;
    /// C: `VectorScale(in, scale, out)`.
    fn scale(self, s: f32) -> Vec3;
    /// C: `VectorNegate(x,y)`.
    fn negated(self) -> Vec3;
    /// C: `VectorLerp(v1, lerp, v2, out)` = `v1 + lerp * (v2 - v1)`.
    fn lerp(self, t: f32, o: Vec3) -> Vec3;
    /// C: `VectorIsNull(v)` — все три компоненты == 0.0f.
    fn is_null(self) -> bool;
}

impl Vec3Ext for Vec3 {
    fn dot(self, o: Vec3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    fn sub(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }

    fn add(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }

    fn scale(self, s: f32) -> Vec3 {
        Vec3::new(self.x * s, self.y * s, self.z * s)
    }

    fn negated(self) -> Vec3 {
        Vec3::new(-self.x, -self.y, -self.z)
    }

    fn lerp(self, t: f32, o: Vec3) -> Vec3 {
        Vec3::new(
            self.x + t * (o.x - self.x),
            self.y + t * (o.y - self.y),
            self.z + t * (o.z - self.z),
        )
    }

    fn is_null(self) -> bool {
        self.x == 0.0 && self.y == 0.0 && self.z == 0.0
    }
}

/// Плоскость клип-дерева. dedup: `mplane_t` (com_model.h) без `pad[2]`;
/// `signbits` в pm_trace только обнуляется для box-hull и нигде не читается — опущен.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MPlane {
    pub normal: Vec3,
    pub dist: f32,
    /// C: `mplane_t.type` — 0,1,2 = X,Y,Z (быстрый тест), >=3 = любой (dot).
    pub typ: u8,
}

impl MPlane {
    /// C: `PlaneDiff(p, plane)` (mathlib.h) = `(type<3 ? p[type] : dot(p,normal)) - dist`.
    pub fn plane_diff(&self, p: Vec3) -> f32 {
        if self.typ < 3 {
            p[self.typ as usize] - self.dist
        } else {
            p.dot(self.normal) - self.dist
        }
    }
}

/// Узел клип-дерева. dedup: `dclipnode_t` (bspfile.h); `short children` расширены до i32.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClipNode {
    pub planenum: i32,
    /// Отрицательные значения — contents-листья (CONTENTS_*).
    pub children: [i32; 2],
}

/// Hull клип-дерева. dedup: `hull_t` (com_model.h); указатели `clipnodes`/`planes`
/// заменены на owned `Vec`, диапазон узлов — `first_clipnode..=last_clipnode`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Hull {
    pub planes: Vec<MPlane>,
    pub clipnodes: Vec<ClipNode>,
    pub first_clipnode: i32,
    pub last_clipnode: i32,
    pub clip_mins: Vec3,
    pub clip_maxs: Vec3,
}

impl Hull {
    /// Пустой hull (аналог NULL-указателей в C: `first >= last`).
    pub fn empty() -> Hull {
        Hull::default()
    }

    pub fn new(
        planes: Vec<MPlane>,
        clipnodes: Vec<ClipNode>,
        first_clipnode: i32,
        last_clipnode: i32,
        clip_mins: Vec3,
        clip_maxs: Vec3,
    ) -> Hull {
        Hull { planes, clipnodes, first_clipnode, last_clipnode, clip_mins, clip_maxs }
    }
}

/// Плоскость результата трейса. dedup: `pmplane_t` (pmtrace.h).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PmPlane {
    pub normal: Vec3,
    pub dist: f32,
}

/// Результат pm-трейса. dedup: `pmtrace_t`/`struct pmtrace_s` (pmtrace.h).
/// `qboolean` -> `bool` (C везде сравнивает только с true/false).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PmTrace {
    /// Если true, plane не валидна.
    pub allsolid: bool,
    /// Начальная точка была в солиде.
    pub startsolid: bool,
    /// Конечная точка в пустом месте / в воде.
    pub inopen: bool,
    pub inwater: bool,
    /// Пройденная доля, 1.0 = ничего не задето.
    pub fraction: f32,
    pub endpos: Vec3,
    /// Нормаль поверхности в точке удара.
    pub plane: PmPlane,
    /// physent в точке удара, -1 = нет.
    pub ent: i32,
    /// Только сервер; pm_trace.c не пишет (всегда 0 из memset).
    pub deltavelocity: Vec3,
    pub hitgroup: i32,
}

/// Минимум BSP-модели, нужный pm_trace. dedup: `model_t` (com_model.h) —
/// только `hulls[]` и `flags`; в C `hulls[MAX_MAP_HULLS=4]`, здесь `Vec`
/// (индексы 0..3 как в C, паника при нехватке — вместо разыменования NULL).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BspModel {
    pub hulls: Vec<Hull>,
    /// C: `model_t.flags` (бит `MODEL_LIQUID`).
    pub flags: i32,
}

/// Минимум студийной модели, нужный pm_trace. dedup: `model_t.type/flags`
/// (реальные хитбоксы строит мир через [`PmWorld::studio_hulls`] =
/// C `Mod_HullForStudio`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StudioModel {
    /// C: `model_t.type` (`modtype_t`); студия = [`MOD_STUDIO`].
    pub model_type: i32,
    /// C: `model_t.flags` (бит `STUDIO_TRACE_HITBOX`).
    pub flags: i32,
}

/// Физическая сущность для трейса. dedup: `physent_t` (pm_defs.h) —
/// только поля, читаемые pm_trace.c.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PhysEnt {
    /// C: `int player` (ненулевое = игрок).
    pub player: i32,
    pub origin: Vec3,
    /// Только для bsp-моделей.
    pub model: Option<BspModel>,
    /// SOLID_BBOX со студийными пересечениями.
    pub studiomodel: Option<StudioModel>,
    /// Только для не-bsp моделей.
    pub mins: Vec3,
    pub maxs: Vec3,
    /// Нужны для rotated hull testing.
    pub angles: Vec3,
    /// `SOLID_*`.
    pub solid: i32,
    /// BSP contents (для SOLID_NOT water brushes).
    pub skin: i32,
    /// `kRender*`; `kRenderNormal` = [`K_RENDER_NORMAL`].
    pub rendermode: i32,
    pub frame: f32,
    pub sequence: i32,
    pub controller: [u8; 4],
    pub blending: [u8; 2],
}

/// Минимум playermove для трейса. dedup: `playermove_t` (pm_defs.h) —
/// только `usehull`, `player_mins/maxs[4]`, `origin`, `server`, `physents`.
/// В C `usehull` индексирует массивы напрямую (0..3); здесь выход за 0..4 — panic.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlayerMove {
    pub origin: Vec3,
    /// 0 = обычный, 1 = ducked, 2 = point hull (pm_defs.h).
    pub usehull: i32,
    pub player_mins: [Vec3; 4],
    pub player_maxs: [Vec3; 4],
    /// C выбирает этим `SV_ClipPMoveToEntity` vs `CL_ClipPMoveToEntity`.
    pub server: bool,
    pub physents: Vec<PhysEnt>,
}

impl PlayerMove {
    /// C: `pmove->player_mins[pmove->usehull]`.
    pub fn player_min(&self) -> Vec3 {
        self.player_mins[self.hull_index()]
    }
    /// C: `pmove->player_maxs[pmove->usehull]`.
    pub fn player_max(&self) -> Vec3 {
        self.player_maxs[self.hull_index()]
    }
    fn hull_index(&self) -> usize {
        match usize::try_from(self.usehull) {
            Ok(i) if i < 4 => i,
            _ => panic!("usehull {} out of range 0..4 (C indexed player_mins[4] directly)", self.usehull),
        }
    }
}

// ============================ PmWorld (зависимости мира) ============================

/// Всё, что pm_trace.c берёт из мира/BSP/движка снаружи, одним трейтом.
/// Реальная реализация — в движке; тесты подставляют fake world.
///
/// В C это: `Mod_HullForStudio`, `Mod_HitgroupForStudioHull`,
/// `SV_ClipPMoveToEntity`/`CL_ClipPMoveToEntity`,
/// `host.features & ENGINE_TRANSFORM_TRACE_AABB`.
pub trait PmWorld {
    /// C: `Mod_HullForStudio(studiomodel, frame, sequence, angles, origin, size, controller, blending, &numhitboxes, NULL)`.
    /// `size` уже посчитан вызывающим: `(player_maxs-player_mins)*0.5`.
    /// Возвращает все hull'ы хитбоксов (пустой Vec = `hullcount < 1`).
    fn studio_hulls(&self, pe: &PhysEnt, size: Vec3) -> Vec<Hull>;

    /// C: `Mod_HitgroupForStudioHull(index)` — таблица `studio_hull_hitgroup[]`,
    /// заполняемая последним вызовом `Mod_HullForStudio`. Реализация обязана
    /// помнить mapping от своего последнего `studio_hulls`.
    fn hitgroup_for_studio_hull(&self, index: i32) -> i32;

    /// C: `SV_ClipPMoveToEntity` (если `server || Host_IsLocalClient() || Host_IsDedicated()`)
    /// иначе `CL_ClipPMoveToEntity`. Здесь выбор передан флагом `server`
    /// (= `pmove.server`); локальный клиент/dedicated сворачиваются в него — см. NEEDS.
    #[allow(clippy::too_many_arguments)] // сигнатура 1-в-1 как C callback
    fn clip_custom(
        &self,
        server: bool,
        pe: &PhysEnt,
        start: Vec3,
        mins: Vec3,
        maxs: Vec3,
        end: Vec3,
        trace: &mut PmTrace,
    );

    /// C: `host.features & ENGINE_TRANSFORM_TRACE_AABB`.
    /// По умолчанию выключено (как при отсутствии фичи в `host.features`).
    fn transform_trace_aabb(&self) -> bool {
        false
    }

    /// C: `PM_HullPointContents` как запрос к миру. По умолчанию — чистый
    /// обход клип-дерева [`hull_point_contents`]; мир может переопределить.
    fn hull_point_contents(&self, hull: Option<&Hull>, num: i32, p: Vec3) -> i32 {
        hull_point_contents(hull, num, p)
    }
}

// ============================ box hull ============================

/// C: `PM_InitBoxHull` — собирает 6 плоскостей и 6 клипнодов box-hull.
/// Возвращает owned hull с dist=0 (в C это статики `pm_boxplanes/pm_boxclipnodes/pm_boxhull`,
/// `firstclipnode=0`, `lastclipnode=5`); `clip_mins/clip_maxs` в C нулевые статики.
pub fn init_box_hull() -> Hull {
    let mut planes = [MPlane::default(); 6];
    let mut clipnodes = [ClipNode::default(); 6];
    for i in 0..6usize {
        clipnodes[i].planenum = i as i32;
        let side = i & 1;
        clipnodes[i].children[side] = CONTENTS_EMPTY;
        if i != 5 {
            clipnodes[i].children[side ^ 1] = (i + 1) as i32;
        } else {
            clipnodes[i].children[side ^ 1] = CONTENTS_SOLID;
        }
        planes[i].typ = (i >> 1) as u8;
        planes[i].normal[i >> 1] = 1.0;
        // signbits = 0 — поле опущено (см. MPlane).
    }
    Hull::new(planes.to_vec(), clipnodes.to_vec(), 0, 5, Vec3::ZERO, Vec3::ZERO)
}

/// C: `Pmove_Init` = `PM_InitBoxHull`. В C заполняет статики; здесь возвращает hull.
pub fn pmove_init() -> Hull {
    init_box_hull()
}

/// C: `PM_HullForBox(mins, maxs)` — прописывает dist'ы в box-hull:
/// `[maxs.x, mins.x, maxs.y, mins.y, maxs.z, mins.z]`, возвращает hull.
/// (В C мутирует статик и возвращает `&pm_boxhull`; следующий вызов
/// перезатрёт dist'ы — вызывающие в pm_trace используют hull немедленно.)
pub fn hull_for_box(mins: Vec3, maxs: Vec3) -> Hull {
    let mut hull = init_box_hull();
    hull.planes[0].dist = maxs.x;
    hull.planes[1].dist = mins.x;
    hull.planes[2].dist = maxs.y;
    hull.planes[3].dist = mins.y;
    hull.planes[4].dist = maxs.z;
    hull.planes[5].dist = mins.z;
    hull
}

// ============================ hull queries ============================

/// C: `PM_HullPointContents(hull, num, p)` — contents точки в клип-дереве.
/// `None` или пустой `planes` (C: `!hull || !hull->planes`, фантомные bmodels)
/// -> [`CONTENTS_NONE`].
pub fn hull_point_contents(hull: Option<&Hull>, mut num: i32, p: Vec3) -> i32 {
    let Some(hull) = hull else { return CONTENTS_NONE };
    if hull.planes.is_empty() {
        return CONTENTS_NONE;
    }
    while num >= 0 {
        let node = &hull.clipnodes[num as usize];
        let plane = &hull.planes[node.planenum as usize];
        num = node.children[(plane.plane_diff(p) < 0.0) as usize];
    }
    num
}

/// C: `PM_HullForBsp(pe, pmove, offset)` — выбор hull'а модели по `usehull`
/// (1->hulls[3], 2->hulls[0], 3->hulls[2], иначе hulls[1]), liquid-override
/// на hulls[0] (кроме `SOLID_TRIGGER`), и `offset = hull.clip_mins - player_mins[usehull] + pe.origin`.
/// Возвращает `(hull, offset)`. Паника при `model == None` (C: `ASSERT(pe && pe->model)`).
pub fn hull_for_bsp<'a>(pe: &'a PhysEnt, pmove: &PlayerMove) -> (&'a Hull, Vec3) {
    let model = pe.model.as_ref().expect("PM_HullForBsp: pe->model is NULL");
    let idx = match pmove.usehull {
        1 => 3,
        2 => 0,
        3 => 2,
        _ => 1,
    };
    let mut hull = &model.hulls[idx];
    // force to use hull0 because other hulls doesn't exist for water
    if model.flags & MODEL_LIQUID != 0 && pe.solid != SOLID_TRIGGER {
        hull = &model.hulls[0];
    }
    let offset = hull.clip_mins.sub(pmove.player_min()).add(pe.origin);
    (hull, offset)
}

/// C: `PM_HullForStudio(pe, pmove, &numhitboxes)` — для игрока бокс по
/// `pe.mins/maxs`, иначе `Mod_HullForStudio` (через [`PmWorld`]).
/// `size = (player_maxs[usehull] - player_mins[usehull]) * 0.5` считается
/// в обоих ветках (в C — до проверки `pe->player`), но игроку не нужен.
pub fn hull_for_studio<W: PmWorld>(world: &W, pe: &PhysEnt, pmove: &PlayerMove) -> Vec<Hull> {
    let size = pmove.player_max().sub(pmove.player_min()).scale(0.5);
    if pe.player != 0 {
        return vec![hull_for_box(pe.mins, pe.maxs)];
    }
    world.studio_hulls(pe, size)
}

// ============================ рекурсивный трейс ============================

/// C: `IS_NAN(x)` — `(bits & nanmask) == nanmask`, `nanmask = 255<<23`.
/// Внимание: это true и для Inf, не только NaN — воспроизведено как есть.
fn is_nan_c(x: f32) -> bool {
    x.to_bits() & (255u32 << 23) == (255u32 << 23)
}

/// C: `PM_RecursiveHullCheck(hull, num, p1f, p2f, p1, p2, trace)` — трейс отрезка
/// по клип-дереву. Возвращает true = «пусто» (выхода не было), false = удар/откат.
/// Битый диапазон узла — panic (C: `Sys_Error("PM_RecursiveHullCheck: bad node number\n")`).
/// `ASSERTNAN` опущен (в C пустой без DEBUGNAN).
#[allow(clippy::manual_clamp)] // C-литерал: два отдельных if, NaN проходит как есть
pub fn recursive_hull_check(
    hull: &Hull,
    num: i32,
    p1f: f32,
    p2f: f32,
    p1: Vec3,
    p2: Vec3,
    trace: &mut PmTrace,
) -> bool {
    // check for empty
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
        return true; // empty
    }

    if hull.first_clipnode >= hull.last_clipnode {
        // studiotrace issues
        trace.allsolid = false;
        trace.inopen = true;
        return true;
    }

    if num < hull.first_clipnode || num > hull.last_clipnode {
        panic!("PM_RecursiveHullCheck: bad node number");
    }

    // find the point distances
    let node = hull.clipnodes[num as usize];
    let plane = hull.planes[node.planenum as usize];
    let (t1, t2) = if plane.typ < 3 {
        (
            p1[plane.typ as usize] - plane.dist,
            p2[plane.typ as usize] - plane.dist,
        )
    } else {
        (p1.dot(plane.normal) - plane.dist, p2.dot(plane.normal) - plane.dist)
    };

    if t1 >= 0.0 && t2 >= 0.0 {
        return recursive_hull_check(hull, node.children[0], p1f, p2f, p1, p2, trace);
    }
    if t1 < 0.0 && t2 < 0.0 {
        return recursive_hull_check(hull, node.children[1], p1f, p2f, p1, p2, trace);
    }

    // put the crosspoint DIST_EPSILON pixels on the near side
    let side = (t1 < 0.0) as usize;
    let mut frac = if side == 1 {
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
    let mut mid = p1.lerp(p2, frac);

    // move up to the node
    if !recursive_hull_check(hull, node.children[side], p1f, midf, p1, mid, trace) {
        return false;
    }

    // this recursion can not be optimized because mid would need to be duplicated on a stack
    // (в Rust mid — значение Vec3, колл выше его не трогает)
    if hull_point_contents(Some(hull), node.children[side ^ 1], mid) != CONTENTS_SOLID {
        // go past the node
        return recursive_hull_check(hull, node.children[side ^ 1], midf, p2f, mid, p2, trace);
    }

    // never got out of the solid area
    if trace.allsolid {
        return false;
    }

    // the other side of the node is solid, this is the impact point
    if side == 0 {
        trace.plane.normal = plane.normal;
        trace.plane.dist = plane.dist;
    } else {
        trace.plane.normal = plane.normal.negated();
        trace.plane.dist = -plane.dist;
    }

    while hull_point_contents(Some(hull), hull.first_clipnode, mid) == CONTENTS_SOLID {
        // shouldn't really happen, but does occasionally
        frac -= 0.1;
        if frac < 0.0 || is_nan_c(frac) {
            trace.fraction = midf;
            trace.endpos = mid;
            // C: MsgDev(D_WARN, "trace backed up past 0.0\n") — лог опущен.
            return false;
        }
        midf = p1f + (p2f - p1f) * frac;
        mid = p1.lerp(p2, frac);
    }

    trace.fraction = midf;
    trace.endpos = mid;
    false
}

// ============================ матрицы (rotated BSP) ============================

/// Матрица 4x4. dedup: `matrix4x4` (matrixlib.h) — `[[f32;4];4]`, строки как в C.
/// DEDUP wave1F: kept-local — вложенный `[[f32; 4]; 4]` (tuple-struct,
/// индексация `m.0[i][j]` по всему файлу) против плоского канонического
/// `matrix4x4 = [f32; 16]` (имя `Mat4` в каноне отсутствует).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Mat4(pub [[f32; 4]; 4]);

/// C: `check_angles(x)` (world.h) — `(int)x` равен ±90/±180/±270 (каст к i32 — trunc как в C).
pub fn check_angles(x: f32) -> bool {
    matches!(x as i32, 90 | 180 | 270 | -90 | -180 | -270)
}

/// C: `Matrix4x4_CreateFromEntity(out, angles, origin, scale)` (matrixlib.c).
/// Ветки по ненулевым ROLL/PITCH/YAW, углы в градусах pitch=angles[0], yaw=angles[1], roll=angles[2].
/// `SinCos` — `f32::sin_cos` (C: sinf/cosf; битовой идентичности с libm не обещаем).
pub fn mat4_create_from_entity(angles: Vec3, origin: Vec3, scale: f32) -> Mat4 {
    const PITCH: usize = 0;
    const YAW: usize = 1;
    const ROLL: usize = 2;
    let mut o = [[0.0f32; 4]; 4];
    if angles[ROLL] != 0.0 {
        let (sy, cy) = (angles[YAW] * (M_PI2 / 360.0)).sin_cos();
        let (sp, cp) = (angles[PITCH] * (M_PI2 / 360.0)).sin_cos();
        let (sr, cr) = (angles[ROLL] * (M_PI2 / 360.0)).sin_cos();
        o[0] = [(cp * cy) * scale, (sr * sp * cy + cr * -sy) * scale, (cr * sp * cy + -sr * -sy) * scale, origin[0]];
        o[1] = [(cp * sy) * scale, (sr * sp * sy + cr * cy) * scale, (cr * sp * sy + -sr * cy) * scale, origin[1]];
        o[2] = [(-sp) * scale, (sr * cp) * scale, (cr * cp) * scale, origin[2]];
    } else if angles[PITCH] != 0.0 {
        let (sy, cy) = (angles[YAW] * (M_PI2 / 360.0)).sin_cos();
        let (sp, cp) = (angles[PITCH] * (M_PI2 / 360.0)).sin_cos();
        o[0] = [(cp * cy) * scale, (-sy) * scale, (sp * cy) * scale, origin[0]];
        o[1] = [(cp * sy) * scale, cy * scale, (sp * sy) * scale, origin[1]];
        o[2] = [(-sp) * scale, 0.0, cp * scale, origin[2]];
    } else if angles[YAW] != 0.0 {
        let (sy, cy) = (angles[YAW] * (M_PI2 / 360.0)).sin_cos();
        o[0] = [cy * scale, (-sy) * scale, 0.0, origin[0]];
        o[1] = [sy * scale, cy * scale, 0.0, origin[1]];
        o[2] = [0.0, 0.0, scale, origin[2]];
    } else {
        o[0] = [scale, 0.0, 0.0, origin[0]];
        o[1] = [0.0, scale, 0.0, origin[1]];
        o[2] = [0.0, 0.0, scale, origin[2]];
    }
    o[3] = [0.0, 0.0, 0.0, 1.0];
    Mat4(o)
}

/// C: `Matrix4x4_VectorITransform(in, v, out)`.
pub fn mat4_vector_itransform(m: &Mat4, v: Vec3) -> Vec3 {
    let dir = Vec3::new(v.x - m.0[0][3], v.y - m.0[1][3], v.z - m.0[2][3]);
    Vec3::new(
        dir.x * m.0[0][0] + dir.y * m.0[1][0] + dir.z * m.0[2][0],
        dir.x * m.0[0][1] + dir.y * m.0[1][1] + dir.z * m.0[2][1],
        dir.x * m.0[0][2] + dir.y * m.0[1][2] + dir.z * m.0[2][2],
    )
}

/// C: `Matrix4x4_TransformPositivePlane(in, normal, d, out, dist)`.
pub fn mat4_transform_positive_plane(m: &Mat4, normal: Vec3, d: f32) -> (Vec3, f32) {
    let scale = (m.0[0][0] * m.0[0][0] + m.0[0][1] * m.0[0][1] + m.0[0][2] * m.0[0][2]).sqrt();
    let iscale = 1.0 / scale;
    let out = Vec3::new(
        (normal.x * m.0[0][0] + normal.y * m.0[0][1] + normal.z * m.0[0][2]) * iscale,
        (normal.x * m.0[1][0] + normal.y * m.0[1][1] + normal.z * m.0[1][2]) * iscale,
        (normal.x * m.0[2][0] + normal.y * m.0[2][1] + normal.z * m.0[2][2]) * iscale,
    );
    let dist = d * scale + (out.x * m.0[0][3] + out.y * m.0[1][3] + out.z * m.0[2][3]);
    (out, dist)
}

/// C: `Matrix4x4_Invert_Simple(out, in1)` — только uniform scale, transpose + 1/scale².
pub fn mat4_invert_simple(m: &Mat4) -> Mat4 {
    let s = m.0;
    let scale = 1.0 / (s[0][0] * s[0][0] + s[0][1] * s[0][1] + s[0][2] * s[0][2]);
    let mut o = [[0.0f32; 4]; 4];
    o[0][0] = s[0][0] * scale;
    o[0][1] = s[1][0] * scale;
    o[0][2] = s[2][0] * scale;
    o[1][0] = s[0][1] * scale;
    o[1][1] = s[1][1] * scale;
    o[1][2] = s[2][1] * scale;
    o[2][0] = s[0][2] * scale;
    o[2][1] = s[1][2] * scale;
    o[2][2] = s[2][2] * scale;
    o[0][3] = -(s[0][3] * o[0][0] + s[1][3] * o[0][1] + s[2][3] * o[0][2]);
    o[1][3] = -(s[0][3] * o[1][0] + s[1][3] * o[1][1] + s[2][3] * o[1][2]);
    o[2][3] = -(s[0][3] * o[2][0] + s[1][3] * o[2][1] + s[2][3] * o[2][2]);
    o[3] = [0.0, 0.0, 0.0, 1.0];
    Mat4(o)
}

/// C: `World_TransformAABB(transform, mins, maxs, outmins, outmaxs)` (world.c) —
/// 8 углов через inverse-матрицу (dot с строками), sanity-check обнуляет при
/// перевёрнутых границах (C там `MsgDev(D_ERROR,...)` — лог опущен).
pub fn world_transform_aabb(m: &Mat4, mins: Vec3, maxs: Vec3) -> (Vec3, Vec3) {
    let it = mat4_invert_simple(m);
    let mut outmins = Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
    let mut outmaxs = Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    // compute a full bounding box
    for i in 0..8 {
        let p1 = Vec3::new(
            if i & 1 != 0 { mins.x } else { maxs.x },
            if i & 2 != 0 { mins.y } else { maxs.y },
            if i & 4 != 0 { mins.z } else { maxs.z },
        );
        let p2 = Vec3::new(p1.dot(Vec3::new(it.0[0][0], it.0[0][1], it.0[0][2])),
                           p1.dot(Vec3::new(it.0[1][0], it.0[1][1], it.0[1][2])),
                           p1.dot(Vec3::new(it.0[2][0], it.0[2][1], it.0[2][2])));
        if p2.x < outmins.x { outmins.x = p2.x; }
        if p2.x > outmaxs.x { outmaxs.x = p2.x; }
        if p2.y < outmins.y { outmins.y = p2.y; }
        if p2.y > outmaxs.y { outmaxs.y = p2.y; }
        if p2.z < outmins.z { outmins.z = p2.z; }
        if p2.z > outmaxs.z { outmaxs.z = p2.z; }
    }
    // sanity check
    if outmins.x > outmaxs.x || outmins.y > outmaxs.y || outmins.z > outmaxs.z {
        return (Vec3::ZERO, Vec3::ZERO);
    }
    (outmins, outmaxs)
}

// ============================ выбор hull'а на сущность ============================

enum HullSource<'a> {
    /// Единственный hull по ссылке (BSP-модель из physent).
    One(&'a Hull),
    /// Owned-набор (box / studio hitboxes). `len() == hullcount`.
    Many(Vec<Hull>),
}

impl HullSource<'_> {
    fn count(&self) -> usize {
        match self {
            HullSource::One(_) => 1,
            HullSource::Many(v) => v.len(),
        }
    }
    fn get(&self, j: usize) -> &Hull {
        match self {
            HullSource::One(h) => h,
            HullSource::Many(v) => &v[j],
        }
    }
    fn any(&self) -> &Hull {
        self.get(0)
    }
}

/// Ветка «не модель, не студия» из `PM_PlayerTraceExt`/`PM_TestPlayerPosition`:
/// расширенный бокс сущности под hull игрока, offset = её origin.
fn expanded_box_hull(pe: &PhysEnt, pmove: &PlayerMove) -> Hull {
    let mins = pe.mins.sub(pmove.player_max());
    let maxs = pe.maxs.sub(pmove.player_min());
    hull_for_box(mins, maxs)
}

/// Трансформ точки в локальное пространство rotated BSP (общий кусок Ext/Test).
/// Возвращает `(pos_l, matrix)`.
fn to_local_rotated<W: PmWorld>(
    world: &W,
    pe: &PhysEnt,
    pmove: &PlayerMove,
    hull0_clip_mins: Vec3,
    offset_in: Vec3,
    p: Vec3,
) -> (Vec3, Mat4) {
    let transform_bbox = world.transform_trace_aabb()
        && (check_angles(pe.angles.x) || check_angles(pe.angles.z))
        && pmove.usehull != 2;
    let matrix = mat4_create_from_entity(
        pe.angles,
        if transform_bbox { pe.origin } else { offset_in },
        1.0,
    );
    let mut pos_l = mat4_vector_itransform(&matrix, p);
    if transform_bbox {
        let (mins, _maxs) = world_transform_aabb(&matrix, pmove.player_min(), pmove.player_max());
        let offset = hull0_clip_mins.sub(mins); // calc new local offset
        for j in 0..3 {
            if pos_l[j] >= 0.0 {
                pos_l[j] -= offset[j];
            } else {
                pos_l[j] += offset[j];
            }
        }
    }
    (pos_l, matrix)
}

// ============================ PM_PlayerTraceExt ============================

/// C: `PM_PlayerTraceExt(pmove, start, end, flags, numents, ents, ignore_pe, pmFilter)`.
/// `pm_filter`: C `pfnIgnore` — ненулевой результат = пропустить сущность;
/// если фильтр задан, `ignore_pe` игнорируется (как в C: else-if).
/// Возвращает суммарный трейс (ближайший удар, `ent` = индекс в `ents`).
#[allow(clippy::too_many_arguments)] // сигнатура 1-в-1 как C PM_PlayerTraceExt
pub fn player_trace_ext<W: PmWorld>(
    world: &W,
    pmove: &PlayerMove,
    start: Vec3,
    end: Vec3,
    flags: i32,
    ents: &[PhysEnt],
    ignore_pe: i32,
    pm_filter: Option<&dyn Fn(&PhysEnt) -> bool>,
) -> PmTrace {
    let mut trace_total = PmTrace { endpos: end, fraction: 1.0, ent: -1, ..Default::default() };

    for (i, pe) in ents.iter().enumerate() {
        if i != 0 && (flags & PM_WORLD_ONLY) != 0 {
            break;
        }

        // run custom user filter
        if let Some(filter) = pm_filter {
            if filter(pe) {
                continue;
            }
        } else if ignore_pe != -1 && i as i32 == ignore_pe {
            continue;
        }

        if pe.model.is_some() && pe.solid == SOLID_NOT && pe.skin != CONTENTS_NONE {
            continue;
        }
        if (flags & PM_GLASS_IGNORE) != 0 && pe.rendermode != K_RENDER_NORMAL {
            continue;
        }
        if (flags & PM_CUSTOM_IGNORE) != 0 && pe.solid == SOLID_CUSTOM {
            continue;
        }

        let mut mins = Vec3::ZERO;
        let mut maxs = Vec3::ZERO;
        let mut offset = Vec3::ZERO;
        let source: HullSource;
        if pe.solid == SOLID_CUSTOM {
            mins = pmove.player_min();
            maxs = pmove.player_max();
            source = HullSource::Many(Vec::new());
        } else if pe.model.is_none() {
            if let Some(studio) = pe.studiomodel {
                if (flags & PM_STUDIO_IGNORE) != 0 {
                    continue;
                }
                if studio.model_type != MOD_STUDIO
                    || (studio.flags & STUDIO_TRACE_HITBOX == 0
                        && (pmove.usehull != 2 || (flags & PM_STUDIO_BOX) != 0))
                {
                    let hull = expanded_box_hull(pe, pmove);
                    offset = pe.origin;
                    source = HullSource::Many(vec![hull]);
                } else {
                    source = HullSource::Many(hull_for_studio(world, pe, pmove));
                    offset = Vec3::ZERO;
                }
            } else {
                let hull = expanded_box_hull(pe, pmove);
                offset = pe.origin;
                source = HullSource::Many(vec![hull]);
            }
        } else {
            let (hull, off) = hull_for_bsp(pe, pmove);
            offset = off;
            source = HullSource::One(hull);
        }
        let hullcount = source.count();

        let rotated = pe.solid == SOLID_BSP && !pe.angles.is_null();

        let (start_l, end_l, matrix) = if rotated {
            // C считает transform_bbox здесь от host.features; to_local_rotated
            // пересчитывает условие так же. Матрица нужна только одна (от start).
            let (s_l, matrix) = to_local_rotated(world, pe, pmove, source.any().clip_mins, offset, start);
            let (e_l, _) = to_local_rotated(world, pe, pmove, source.any().clip_mins, offset, end);
            (s_l, e_l, Some(matrix))
        } else {
            (start.sub(offset), end.sub(offset), None)
        };

        let mut trace_bbox = PmTrace { endpos: end, allsolid: true, fraction: 1.0, ..Default::default() };

        if hullcount < 1 && pe.solid != SOLID_CUSTOM {
            // g-cont. probably this never happens
            trace_bbox.allsolid = false;
        } else if pe.solid == SOLID_CUSTOM {
            // run custom sweep callback
            world.clip_custom(pmove.server, pe, start, mins, maxs, end, &mut trace_bbox);
        } else if hullcount == 1 {
            let hull = source.any();
            recursive_hull_check(hull, hull.first_clipnode, 0.0, 1.0, start_l, end_l, &mut trace_bbox);
        } else {
            let mut last_hitgroup = 0;
            for j in 0..hullcount {
                let mut trace_hitbox = PmTrace { endpos: end, allsolid: true, fraction: 1.0, ..Default::default() };

                let hull = source.get(j);
                recursive_hull_check(hull, hull.first_clipnode, 0.0, 1.0, start_l, end_l, &mut trace_hitbox);

                if j == 0
                    || trace_hitbox.allsolid
                    || trace_hitbox.startsolid
                    || trace_hitbox.fraction < trace_bbox.fraction
                {
                    if trace_bbox.startsolid {
                        trace_bbox = trace_hitbox;
                        trace_bbox.startsolid = true;
                    } else {
                        trace_bbox = trace_hitbox;
                    }
                    last_hitgroup = j as i32;
                }
            }
            trace_bbox.hitgroup = world.hitgroup_for_studio_hull(last_hitgroup);
        }

        if trace_bbox.allsolid {
            trace_bbox.startsolid = true;
        }
        if trace_bbox.startsolid {
            trace_bbox.fraction = 0.0;
        }

        if !trace_bbox.startsolid {
            trace_bbox.endpos = start.lerp(end, trace_bbox.fraction);
            if let Some(matrix) = matrix {
                let temp = trace_bbox.plane.normal;
                let (n, d) = mat4_transform_positive_plane(&matrix, temp, trace_bbox.plane.dist);
                trace_bbox.plane.normal = n;
                trace_bbox.plane.dist = d;
            } else {
                trace_bbox.plane.dist = trace_bbox.endpos.dot(trace_bbox.plane.normal);
            }
        }

        if trace_bbox.fraction < trace_total.fraction {
            trace_total = trace_bbox;
            trace_total.ent = i as i32;
        }
    }

    trace_total
}

// ============================ PM_TestPlayerPosition ============================

/// C: `PM_TestPlayerPosition(pmove, pos, ptrace, pmFilter)` — индекс первой
/// сущности, в которой точка `pos` внутри солида, или -1.
/// Если `ptrace` задан — туда пишется результат zero-length `PM_PlayerTraceExt`
/// от `pmove.origin` (как в C, до цикла проверки).
pub fn test_player_position<W: PmWorld>(
    world: &W,
    pmove: &PlayerMove,
    pos: Vec3,
    ptrace: Option<&mut PmTrace>,
    pm_filter: Option<&dyn Fn(&PhysEnt) -> bool>,
) -> i32 {
    let trace = player_trace_ext(world, pmove, pmove.origin, pmove.origin, 0, &pmove.physents, -1, pm_filter);
    if let Some(out) = ptrace {
        *out = trace;
    }

    for (i, pe) in pmove.physents.iter().enumerate() {
        // run custom user filter
        if let Some(filter) = pm_filter {
            if filter(pe) {
                continue;
            }
        }

        if pe.model.is_some() && pe.solid == SOLID_NOT && pe.skin != CONTENTS_NONE {
            continue;
        }

        let mut mins = Vec3::ZERO;
        let mut maxs = Vec3::ZERO;
        let mut offset = Vec3::ZERO;
        let source: HullSource;
        if pe.solid == SOLID_CUSTOM {
            mins = pmove.player_min();
            maxs = pmove.player_max();
            source = HullSource::Many(Vec::new());
        } else if pe.model.is_some() {
            let (hull, off) = hull_for_bsp(pe, pmove);
            offset = off;
            source = HullSource::One(hull);
        } else if !matches!(pe.studiomodel, Some(s) if s.model_type == MOD_STUDIO
            && ((s.flags & STUDIO_TRACE_HITBOX) != 0 || pmove.usehull == 2))
        {
            // инверсия C-условия (!studio || type!=studio || (!hitbox && usehull!=2))
            // без флага PM_STUDIO_BOX — здесь flags нет
            let hull = expanded_box_hull(pe, pmove);
            offset = pe.origin;
            source = HullSource::Many(vec![hull]);
        } else {
            source = HullSource::Many(hull_for_studio(world, pe, pmove));
            offset = Vec3::ZERO;
        }
        let hullcount = source.count();

        // CM_TransformedPointContents :-)
        let pos_l = if pe.solid == SOLID_BSP && !pe.angles.is_null() {
            let (p_l, _matrix) = to_local_rotated(world, pe, pmove, source.any().clip_mins, offset, pos);
            p_l
        } else {
            // offset the test point appropriately for this hull.
            pos.sub(offset)
        };

        if pe.solid == SOLID_CUSTOM {
            let mut trace = PmTrace { endpos: pos, allsolid: true, fraction: 1.0, ..Default::default() };

            // run custom sweep callback
            world.clip_custom(pmove.server, pe, pos, mins, maxs, pos, &mut trace);
            // if we inside the custom hull
            if trace.allsolid {
                return i as i32;
            }
        } else if hullcount == 1 {
            let hull = source.any();
            if hull_point_contents(Some(hull), hull.first_clipnode, pos_l) == CONTENTS_SOLID {
                return i as i32;
            }
        } else {
            // hullcount==0 (пустые studio hull'ы): C-цикл по 0 ничего не находит
            for j in 0..hullcount {
                let hull = source.get(j);
                if hull_point_contents(Some(hull), hull.first_clipnode, pos_l) == CONTENTS_SOLID {
                    return i as i32;
                }
            }
        }
    }

    -1 // didn't hit anything
}
