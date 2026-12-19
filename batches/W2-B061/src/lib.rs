//! Порт `xash3d/engine/common/world.c` (256 строк) + `world.h` (108 строк)
//! — общие рутины BSP-мира: intrusive-линки сущностей, move-bounds,
//! объединение трейсов, трансформация AABB, приоритет contents,
//! BoxOnPlaneSide.
//!
//! Зависимые типы (link_t, trace_t, mplane_t, hull_t, dclipnode_t,
//! plane_t, edict_t, contents-константы, event_args_t) включены локально
//! под теми же именами и помечены `dedup` — интегратору смержить с
//! каноническими (com_model.h / const.h / bspfile.h / event_args.h).
//!
//! `SV_RecursiveHullCheck` объявлен в world.h, но определён в
//! `engine/server/sv_world.c` (не в этой паре) — портирован оттуда по
//! настоящему через локальный трейс [`HullTrace`]: рекурсия по clipnode,
//! backup-цикл у плоскости, заполнение trace_t. Конкретная реализация
//! трейса — [`LocalHull`] (Vec'и вместо указателей), `point_contents`
//! в ней — настоящий обход дерева как `PM_HullPointContents`.
//!
//! qboolean — repr(C)-enum (4 байта в C), не bool-алиас (как в W2-B007).

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::os::raw::c_void;

// ===================== dedup: базовые типы =====================

/// dedup: `typedef unsigned char byte;`
pub type byte = u8;
/// dedup: `typedef unsigned short word;`
pub type word = u16;
/// dedup: `typedef float vec_t;`
pub type vec_t = f32;
/// dedup: `typedef vec_t vec3_t[3];`
pub type vec3_t = [f32; 3];
/// dedup: `typedef vec_t matrix4x4[4][4];`
pub type matrix4x4 = [[f32; 4]; 4];
/// dedup: `typedef const matrix4x4 cmatrix4x4;` (входная версия)
pub type cmatrix4x4 = [[f32; 4]; 4];

/// dedup: `typedef enum { false, true } qboolean;` (4 байта в C).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum qboolean {
    #[default]
    False = 0,
    True = 1,
}
/// C-вариант `false`.
pub const FALSE: qboolean = qboolean::False;
/// C-вариант `true`.
pub const TRUE: qboolean = qboolean::True;
impl qboolean {
    /// Удобство для проверок в стиле C `if (trace->allsolid)`.
    pub fn is_true(self) -> bool {
        self == qboolean::True
    }
    pub fn as_bool(self) -> bool {
        self == qboolean::True
    }
}
impl From<bool> for qboolean {
    fn from(b: bool) -> Self {
        if b {
            qboolean::True
        } else {
            qboolean::False
        }
    }
}
impl From<qboolean> for bool {
    fn from(q: qboolean) -> Self {
        q.is_true()
    }
}

// ===================== константы из world.h =====================

/// C: `#define MOVE_NORMAL 0` — normal trace.
pub const MOVE_NORMAL: i32 = 0;
/// C: `#define MOVE_NOMONSTERS 1` — ignore monsters.
pub const MOVE_NOMONSTERS: i32 = 1;
/// C: `#define MOVE_MISSILE 2` — extra size for monsters.
pub const MOVE_MISSILE: i32 = 2;

/// C: `#define FMOVE_IGNORE_GLASS 0x100`
pub const FMOVE_IGNORE_GLASS: i32 = 0x100;
/// C: `#define FMOVE_SIMPLEBOX 0x200`
pub const FMOVE_SIMPLEBOX: i32 = 0x200;

/// C: `#define CONTENTS_NONE 0` — no custom contents specified.
pub const CONTENTS_NONE: i32 = 0;

// Лимиты area-checking (world.h; сами areanode'ы — другой батч).
/// C: `#define MAX_TOTAL_ENT_LEAFS 128`
pub const MAX_TOTAL_ENT_LEAFS: i32 = 128;
/// C: `#define AREA_NODES 32`
pub const AREA_NODES: i32 = 32;
/// C: `#define AREA_DEPTH 4`
pub const AREA_DEPTH: i32 = 4;

/// C: `#define MAX_EVENT_QUEUE 64`
pub const MAX_EVENT_QUEUE: usize = 64;

/// dedup: `#define DIST_EPSILON (1.0f/32.0f)` (mod_local.h) — нужен рекурсии.
pub const DIST_EPSILON: f32 = 1.0f32 / 32.0f32;

// ===================== dedup: contents (const.h) =====================

/// dedup: contents of a spot in the world (common/const.h).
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
pub const CONTENT_FLYFIELD: i32 = -17;
pub const CONTENT_GRAVITY_FLYFIELD: i32 = -18;
pub const CONTENT_FOG: i32 = -19;

// ===================== dedup: entity linking (const.h) =====================

/// dedup: C `typedef struct link_s { struct link_s *prev, *next; } link_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct link_t {
    pub prev: *mut link_t,
    pub next: *mut link_t,
}
impl Default for link_t {
    fn default() -> Self {
        Self {
            prev: std::ptr::null_mut(),
            next: std::ptr::null_mut(),
        }
    }
}
impl PartialEq for link_t {
    fn eq(&self, other: &Self) -> bool {
        self.prev == other.prev && self.next == other.next
    }
}

/// dedup: `typedef struct link_s link_t;` — алиас-имя C.
pub type link_s = link_t;

/// dedup: `typedef struct edict_s edict_t;` — непрозрачный в C; здесь
/// минимальный opaque, нужен только как `trace_t.ent` (указатель).
#[repr(C)]
#[derive(Debug)]
pub struct edict_t {
    _opaque: [u8; 0],
    _phantom: std::marker::PhantomData<c_void>,
}

// ===================== dedup: plane / trace (const.h) =====================

/// dedup: C `typedef struct { vec3_t normal; float dist; } plane_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct plane_t {
    pub normal: vec3_t,
    pub dist: f32,
}

/// dedup: C `trace_t` (common/const.h) — поля и порядок как в C.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct trace_t {
    pub allsolid: qboolean,
    pub startsolid: qboolean,
    pub inopen: qboolean,
    pub inwater: qboolean,
    pub fraction: f32,
    pub endpos: vec3_t,
    pub plane: plane_t,
    pub ent: *mut edict_t,
    pub hitgroup: i32,
}
impl Default for trace_t {
    fn default() -> Self {
        Self {
            allsolid: qboolean::False,
            startsolid: qboolean::False,
            inopen: qboolean::False,
            inwater: qboolean::False,
            fraction: 0.0,
            endpos: [0.0; 3],
            plane: plane_t::default(),
            ent: std::ptr::null_mut(),
            hitgroup: 0,
        }
    }
}
impl PartialEq for trace_t {
    fn eq(&self, o: &Self) -> bool {
        self.allsolid == o.allsolid
            && self.startsolid == o.startsolid
            && self.inopen == o.inopen
            && self.inwater == o.inwater
            && self.fraction == o.fraction
            && self.endpos == o.endpos
            && self.plane == o.plane
            && self.ent == o.ent
            && self.hitgroup == o.hitgroup
    }
}

// ===================== dedup: mplane / clipnode / hull (BSP) =====================

/// dedup: C `mplane_t` (com_model.h). Поле `type` в Rust — `type_`.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct mplane_t {
    pub normal: vec3_t,
    pub dist: f32,
    pub type_: byte,
    pub signbits: byte,
    pub pad: [byte; 2],
}

/// dedup: C `dclipnode_t` (bspfile.h): planenum + children (отрицательные — contents).
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct dclipnode_t {
    pub planenum: i32,
    pub children: [i16; 2],
}

/// Трейс BSP-халла для [`sv_recursive_hull_check`].
///
/// Минимальный локальный контракт вместо `hull_t*` + глобального
/// `PM_HullPointContents`: бэкенд отдаёт плоскости/clipnode по номерам
/// и умеет `point_contents` (contents точки от узла `num` вниз).
pub trait HullTrace {
    fn clipnode(&self, num: i32) -> dclipnode_t;
    fn plane(&self, planenum: i32) -> mplane_t;
    fn first_clipnode(&self) -> i32;
    fn last_clipnode(&self) -> i32;
    fn has_clipnodes(&self) -> bool;
    /// Аналог `PM_HullPointContents(hull, num, p)`.
    fn point_contents(&self, num: i32, p: &vec3_t) -> i32;
}

/// dedup: минимальный конкретный халл — C `hull_t` (com_model.h), но
/// clipnodes/planes — `Vec` вместо сырых указателей. marked dedup:
/// интегратору заменить на канонический hull_t при слиянии.
#[derive(Debug, Clone, Default)]
pub struct LocalHull {
    pub clipnodes: Vec<dclipnode_t>,
    pub planes: Vec<mplane_t>,
    pub firstclipnode: i32,
    pub lastclipnode: i32,
    pub clip_mins: vec3_t,
    pub clip_maxs: vec3_t,
}
/// dedup-алиас под C-имя.
pub type hull_t = LocalHull;

/// C: `PlaneDiff(p, plane)` — signed distance точки до плоскости
/// (axial-путь при type < 3, иначе dot). dedup-хелпер из pm_trace.c.
pub fn plane_diff(p: &vec3_t, plane: &mplane_t) -> f32 {
    if plane.type_ < 3 {
        p[plane.type_ as usize] - plane.dist
    } else {
        dot_product(&plane.normal, p) - plane.dist
    }
}

impl LocalHull {
    /// Настоящий `PM_HullPointContents` (pm_trace.c): спуск по дереву
    /// до отрицательного num (contents). Пустые planes — CONTENTS_NONE.
    pub fn hull_point_contents(&self, mut num: i32, p: &vec3_t) -> i32 {
        if self.planes.is_empty() {
            return CONTENTS_NONE;
        }
        while num >= 0 {
            let node = &self.clipnodes[num as usize];
            let plane = &self.planes[node.planenum as usize];
            let side = (plane_diff(p, plane) < 0.0) as usize;
            num = node.children[side] as i32;
        }
        num
    }
}

impl HullTrace for LocalHull {
    fn clipnode(&self, num: i32) -> dclipnode_t {
        self.clipnodes[num as usize]
    }
    fn plane(&self, planenum: i32) -> mplane_t {
        self.planes[planenum as usize]
    }
    fn first_clipnode(&self) -> i32 {
        self.firstclipnode
    }
    fn last_clipnode(&self) -> i32 {
        self.lastclipnode
    }
    fn has_clipnodes(&self) -> bool {
        !self.clipnodes.is_empty()
    }
    fn point_contents(&self, num: i32, p: &vec3_t) -> i32 {
        self.hull_point_contents(num, p)
    }
}

// ===================== dedup: events (world.h, хвост заголовка) =====================

/// dedup: `#define FEVENT_ORIGIN (1<<0)` (event_args.h).
pub const FEVENT_ORIGIN: i32 = 1 << 0;
/// dedup: `#define FEVENT_ANGLES (1<<1)` (event_args.h).
pub const FEVENT_ANGLES: i32 = 1 << 1;

/// dedup: C `event_args_t` (common/event_args.h) — полный, без сокращений.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct event_args_t {
    pub flags: i32,
    pub entindex: i32,
    pub origin: vec3_t,
    pub angles: vec3_t,
    pub velocity: vec3_t,
    pub ducking: i32,
    pub fparam1: f32,
    pub fparam2: f32,
    pub iparam1: i32,
    pub iparam2: i32,
    pub bparam1: i32,
    pub bparam2: i32,
}

/// C: `event_info_t` (world.h). `index == 0` — не в использовании.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct event_info_t {
    pub index: word,
    pub packet_index: i16,
    pub entity_index: i16,
    pub fire_time: f32,
    pub args: event_args_t,
    pub flags: i32,
}

/// C: `event_state_t` (world.h).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct event_state_t {
    pub ei: [event_info_t; MAX_EVENT_QUEUE],
}
impl Default for event_state_t {
    fn default() -> Self {
        Self {
            ei: [event_info_t::default(); MAX_EVENT_QUEUE],
        }
    }
}

// ===================== world.c: константы и линки =====================

/// C: `const char *et_name[]` (world.c, "just for debug").
pub const ET_NAME: [&str; 5] = ["normal", "player", "tempentity", "beam", "fragmented"];
/// Алиас под C-имя.
#[allow(non_upper_case_globals)]
pub const et_name: [&str; 5] = ET_NAME;

/// C: `ClearLink` — новый headnode: `l->prev = l->next = l`.
///
/// # Safety
/// `l` должен быть валидным не-null указателем (как в C).
pub unsafe fn clear_link(l: *mut link_t) {
    debug_assert!(!l.is_null());
    unsafe {
        (*l).prev = l;
        (*l).next = l;
    }
}

/// C: `RemoveLink` — вынуть из цепочки (собственные prev/next не трогает).
///
/// # Safety
/// `l` и его соседи должны быть валидны (как в C).
pub unsafe fn remove_link(l: *mut link_t) {
    debug_assert!(!l.is_null());
    unsafe {
        (*(*l).next).prev = (*l).prev;
        (*(*l).prev).next = (*l).next;
    }
}

/// C: `InsertLinkBefore` — вставить `l` перед `before`
/// (trigger и solid сущности держат раздельно разными head'ами).
///
/// # Safety
/// Оба указателя валидны и `before` уже в цепочке (как в C).
pub unsafe fn insert_link_before(l: *mut link_t, before: *mut link_t) {
    debug_assert!(!l.is_null() && !before.is_null());
    unsafe {
        (*l).next = before;
        (*l).prev = (*before).prev;
        (*(*l).prev).next = l;
        (*(*l).next).prev = l;
    }
}

// ===================== world.c: геометрия трейсов =====================

fn dot_product(a: &vec3_t, b: &vec3_t) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn vector_clear(v: &mut vec3_t) {
    v[0] = 0.0;
    v[1] = 0.0;
    v[2] = 0.0;
}

fn vector_lerp(a: &vec3_t, t: f32, b: &vec3_t) -> vec3_t {
    [
        a[0] + t * (b[0] - a[0]),
        a[1] + t * (b[1] - a[1]),
        a[2] + t * (b[2] - a[2]),
    ]
}

/// dedup: C `ClearBounds` (mathlib.c): mins = 999999, maxs = -999999.
pub fn clear_bounds(mins: &mut vec3_t, maxs: &mut vec3_t) {
    mins[0] = 999999.0;
    mins[1] = 999999.0;
    mins[2] = 999999.0;
    maxs[0] = -999999.0;
    maxs[1] = -999999.0;
    maxs[2] = -999999.0;
}

/// dedup: C `Matrix4x4_Invert_Simple` (matrixlib.c) — обратная только для
/// uniform scale + rotation + translate: транспонирование 3x3, умноженное
/// на квадрат обратного масштаба первой строки.
pub fn matrix4x4_invert_simple(out: &mut matrix4x4, in1: &cmatrix4x4) {
    let scale = 1.0f32 / (in1[0][0] * in1[0][0] + in1[0][1] * in1[0][1] + in1[0][2] * in1[0][2]);
    out[0][0] = in1[0][0] * scale;
    out[0][1] = in1[1][0] * scale;
    out[0][2] = in1[2][0] * scale;
    out[1][0] = in1[0][1] * scale;
    out[1][1] = in1[1][1] * scale;
    out[1][2] = in1[2][1] * scale;
    out[2][0] = in1[0][2] * scale;
    out[2][1] = in1[1][2] * scale;
    out[2][2] = in1[2][2] * scale;
    out[0][3] = -(in1[0][3] * out[0][0] + in1[1][3] * out[0][1] + in1[2][3] * out[0][2]);
    out[1][3] = -(in1[0][3] * out[1][0] + in1[1][3] * out[1][1] + in1[2][3] * out[1][2]);
    out[2][3] = -(in1[0][3] * out[2][0] + in1[1][3] * out[2][1] + in1[2][3] * out[2][2]);
    out[3][0] = 0.0;
    out[3][1] = 0.0;
    out[3][2] = 0.0;
    out[3][3] = 1.0;
}

/// C: `World_MoveBounds` — бокс, заметённый движением от `start` к `end`
/// с розміром `mins/maxs`, с запасом 1.0 в каждую сторону.
pub fn world_move_bounds(
    start: &vec3_t,
    mins: &vec3_t,
    maxs: &vec3_t,
    end: &vec3_t,
    boxmins: &mut vec3_t,
    boxmaxs: &mut vec3_t,
) {
    for i in 0..3 {
        if end[i] > start[i] {
            boxmins[i] = start[i] + mins[i] - 1.0;
            boxmaxs[i] = end[i] + maxs[i] + 1.0;
        } else {
            boxmins[i] = end[i] + mins[i] - 1.0;
            boxmaxs[i] = start[i] + maxs[i] + 1.0;
        }
    }
}

/// Удобная версия [`world_move_bounds`] с возвратом пары.
pub fn move_bounds(start: &vec3_t, mins: &vec3_t, maxs: &vec3_t, end: &vec3_t) -> (vec3_t, vec3_t) {
    let mut boxmins = [0.0; 3];
    let mut boxmaxs = [0.0; 3];
    world_move_bounds(start, mins, maxs, end, &mut boxmins, &mut boxmaxs);
    (boxmins, boxmaxs)
}

/// C: `World_CombineTraces` — если новый трейс «лучше» (allsolid /
/// startsolid / меньшая fraction), он заменяет cliptrace целиком и
/// получает `ent = touch`; при этом startsolid старого cliptrace
/// сохраняется (ветка C копирует и форсит флаг обратно в true).
/// Возвращает актуальный cliptrace (копию, как C по значению).
pub fn world_combine_traces(
    cliptrace: &mut trace_t,
    trace: &mut trace_t,
    touch: *mut edict_t,
) -> trace_t {
    if trace.allsolid.is_true() || trace.startsolid.is_true() || trace.fraction < cliptrace.fraction {
        trace.ent = touch;
        let was_startsolid = cliptrace.startsolid.is_true();
        *cliptrace = *trace;
        if was_startsolid {
            cliptrace.startsolid = qboolean::True;
        }
    }
    *cliptrace
}

/// C: `World_TransformAABB` — AABB заданного бокса, протрансформированного
/// обратной («простой») матрицей `transform`; все 8 углов, min/max.
/// Sanity-check: если mins > maxs по какой-то оси — оба вектора в ноль
/// (в C там ещё `MsgDev(D_ERROR, ...)` — здесь без лога).
/// Как в C, участвуют только первые 3 элемента строк обратной матрицы
/// (vec3 DotProduct) — translation-столбец инверсии не применяется.
pub fn world_transform_aabb(
    transform: &matrix4x4,
    mins: &vec3_t,
    maxs: &vec3_t,
    outmins: &mut vec3_t,
    outmaxs: &mut vec3_t,
) {
    let mut itransform: matrix4x4 = [[0.0; 4]; 4];
    matrix4x4_invert_simple(&mut itransform, transform);
    clear_bounds(outmins, outmaxs);

    for i in 0..8 {
        let p1: vec3_t = [
            if i & 1 != 0 { mins[0] } else { maxs[0] },
            if i & 2 != 0 { mins[1] } else { maxs[1] },
            if i & 4 != 0 { mins[2] } else { maxs[2] },
        ];
        let row = |r: usize| -> vec3_t { [itransform[r][0], itransform[r][1], itransform[r][2]] };
        let p2: vec3_t = [
            dot_product(&p1, &row(0)),
            dot_product(&p1, &row(1)),
            dot_product(&p1, &row(2)),
        ];
        // Примечание: DotProduct в C берёт первые 3 элемента строки матрицы.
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
            vector_clear(outmins);
            vector_clear(outmaxs);
            return;
        }
    }
}

/// Удобная версия [`world_transform_aabb`] с возвратом пары.
pub fn transform_aabb(transform: &matrix4x4, mins: &vec3_t, maxs: &vec3_t) -> (vec3_t, vec3_t) {
    let mut outmins = [0.0; 3];
    let mut outmaxs = [0.0; 3];
    world_transform_aabb(transform, mins, maxs, &mut outmins, &mut outmaxs);
    (outmins, outmaxs)
}

/// C: `RankForContents` — приоритет contents для выбора «главного»
/// содержимого точки; любой user-contents (> стандартных) — выше всех (13).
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

/// C: `BoxOnPlaneSide` — 1, 2 или 1+2: какая сторона(ы) плоскости
/// пересекается боксом (signbits-переключатель дословно как в C).
pub fn box_on_plane_side(emins: &vec3_t, emaxs: &vec3_t, p: &mplane_t) -> i32 {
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
            p.normal[0] * emaxs[0] + p.normal[1] * emaxs[1] + p.normal[2] * emins[2],
        ),
        4 => (
            p.normal[0] * emaxs[0] + p.normal[1] * emaxs[1] + p.normal[2] * emins[2],
            p.normal[0] * emins[0] + p.normal[1] * emins[1] + p.normal[2] * emaxs[2],
        ),
        5 => (
            p.normal[0] * emins[0] + p.normal[1] * emaxs[1] + p.normal[2] * emins[2],
            p.normal[0] * emaxs[0] + p.normal[1] * emins[1] + p.normal[2] * emaxs[2],
        ),
        6 => (
            p.normal[0] * emaxs[0] + p.normal[1] * emins[1] + p.normal[2] * emins[2],
            p.normal[0] * emins[0] + p.normal[1] * emaxs[1] + p.normal[2] * emaxs[2],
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

/// C-макрос `BOX_ON_PLANE_SIDE`: axial-плоскости (type < 3) — быстрый путь,
/// остальные — [`box_on_plane_side`].
pub fn box_on_plane_side_macro(emins: &vec3_t, emaxs: &vec3_t, p: &mplane_t) -> i32 {
    if p.type_ < 3 {
        let t = p.type_ as usize;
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

/// C-макрос `check_angles(x)`: (int)x равен ±90/±180/±270.
pub fn check_angles(x: f32) -> bool {
    let i = x as i32;
    i == 90 || i == 180 || i == 270 || i == -90 || i == -180 || i == -270
}

// ===================== SV_RecursiveHullCheck (объявлен в world.h) =====================

/// Порт `SV_RecursiveHullCheck` из `engine/server/sv_world.c` (в world.c
/// тела нет — только декларация в world.h): рекурсивный трейс отрезка
/// `p1..p2` (параметр `p1f..p2f`) через дерево clipnode'ов халла.
///
/// Возвращает true, если отрезок целиком в пустоте (trace заполнен
/// inopen/inwater/startsolid как в C), false — при ударе о solid
/// (trace.fraction/endpos/plane заполнены) либо если халл пуст.
/// Bad node number — panic (аналог `Host_Error` в C).
pub fn sv_recursive_hull_check<H: HullTrace>(
    hull: &H,
    num: i32,
    p1f: f32,
    p2f: f32,
    p1: &vec3_t,
    p2: &vec3_t,
    trace: &mut trace_t,
) -> bool {
    if num < 0 {
        if num != CONTENTS_SOLID {
            trace.allsolid = qboolean::False;
            if num == CONTENTS_EMPTY {
                trace.inopen = qboolean::True;
            } else {
                trace.inwater = qboolean::True;
            }
        } else {
            trace.startsolid = qboolean::True;
        }
        return true; // empty
    }

    if num < hull.first_clipnode() || num > hull.last_clipnode() {
        panic!("SV_RecursiveHullCheck: bad node number");
    }
    if !hull.has_clipnodes() {
        return false;
    }

    let node = hull.clipnode(num);
    let plane = hull.plane(node.planenum);
    let t1 = plane_diff(p1, &plane);
    let t2 = plane_diff(p2, &plane);
    debug_assert!(!t1.is_nan() && !t2.is_nan());

    if t1 >= 0.0 && t2 >= 0.0 {
        return sv_recursive_hull_check(hull, node.children[0] as i32, p1f, p2f, p1, p2, trace);
    }
    if t1 < 0.0 && t2 < 0.0 {
        return sv_recursive_hull_check(hull, node.children[1] as i32, p1f, p2f, p1, p2, trace);
    }

    // Точка пересечения — на DIST_EPSILON ближе к началу отрезка.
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

    if !sv_recursive_hull_check(hull, node.children[side] as i32, p1f, midf, p1, &mid, trace) {
        return false;
    }

    let other = node.children[side ^ 1] as i32;
    if hull.point_contents(other, &mid) != CONTENTS_SOLID {
        // Проходим узел насквозь.
        return sv_recursive_hull_check(hull, other, midf, p2f, &mid, p2, trace);
    }

    if trace.allsolid.is_true() {
        return false; // never got out of the solid area
    }

    // Другая сторона узла — solid: это точка удара.
    if side == 0 {
        trace.plane.normal = plane.normal;
        trace.plane.dist = plane.dist;
    } else {
        trace.plane.normal = [-plane.normal[0], -plane.normal[1], -plane.normal[2]];
        trace.plane.dist = -plane.dist;
    }

    while hull.point_contents(hull.first_clipnode(), &mid) == CONTENTS_SOLID {
        // "shouldn't really happen, but does occasionally"
        frac -= 0.1;
        if frac < 0.0 || frac.is_nan() {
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

// ===================== тесты =====================

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, y: f32, z: f32) -> vec3_t {
        [x, y, z]
    }

    #[test]
    fn rank_order() {
        assert_eq!(rank_for_contents(CONTENTS_EMPTY), 0);
        assert_eq!(rank_for_contents(CONTENTS_WATER), 1);
        assert_eq!(rank_for_contents(CONTENTS_TRANSLUCENT), 2);
        assert_eq!(rank_for_contents(CONTENTS_CURRENT_0), 3);
        assert_eq!(rank_for_contents(CONTENTS_CURRENT_DOWN), 8);
        assert_eq!(rank_for_contents(CONTENTS_SLIME), 9);
        assert_eq!(rank_for_contents(CONTENTS_LAVA), 10);
        assert_eq!(rank_for_contents(CONTENTS_SKY), 11);
        assert_eq!(rank_for_contents(CONTENTS_SOLID), 12);
        assert_eq!(rank_for_contents(-42), 13);
        assert_eq!(rank_for_contents(7), 13);
    }

    #[test]
    fn constants_spot() {
        assert_eq!(MOVE_NORMAL, 0);
        assert_eq!(MOVE_NOMONSTERS, 1);
        assert_eq!(MOVE_MISSILE, 2);
        assert_eq!(FMOVE_IGNORE_GLASS, 0x100);
        assert_eq!(FMOVE_SIMPLEBOX, 0x200);
        assert_eq!(CONTENTS_NONE, 0);
        assert_eq!(MAX_TOTAL_ENT_LEAFS, 128);
        assert_eq!(AREA_NODES, 32);
        assert_eq!(AREA_DEPTH, 4);
        assert_eq!(MAX_EVENT_QUEUE, 64);
        assert_eq!(ET_NAME, ["normal", "player", "tempentity", "beam", "fragmented"]);
        assert_eq!(CONTENTS_EMPTY, -1);
        assert_eq!(CONTENTS_SOLID, -2);
        assert_eq!(CONTENTS_CURRENT_0, -9);
        assert_eq!(CONTENTS_TRANSLUCENT, -15);
    }

    #[test]
    fn move_bounds_both_directions() {
        let mins = v(-16.0, -16.0, -36.0);
        let maxs = v(16.0, 16.0, 36.0);
        let (bmin, bmax) = move_bounds(&v(0.0, 0.0, 0.0), &mins, &maxs, &v(100.0, -50.0, 10.0));
        assert_eq!(bmin, v(-17.0, -67.0, -37.0));
        assert_eq!(bmax, v(117.0, 17.0, 47.0));
        // Равные start/end идут в else-ветку C (end > start ложно).
        let (bmin, bmax) = move_bounds(&v(5.0, 5.0, 5.0), &mins, &maxs, &v(5.0, 5.0, 5.0));
        assert_eq!(bmin, v(-12.0, -12.0, -32.0));
        assert_eq!(bmax, v(22.0, 22.0, 42.0));
    }

    #[test]
    fn combine_traces_rules() {
        let mut cli = trace_t {
            fraction: 0.9,
            ..Default::default()
        };
        let mut tr = trace_t {
            fraction: 0.5,
            hitgroup: 3,
            ..Default::default()
        };
        let out = world_combine_traces(&mut cli, &mut tr, std::ptr::null_mut());
        assert_eq!(out.fraction, 0.5);
        assert_eq!(out.hitgroup, 3);

        // Худший трейс не заменяет.
        let mut tr2 = trace_t {
            fraction: 0.95,
            hitgroup: 7,
            ..Default::default()
        };
        let out = world_combine_traces(&mut cli, &mut tr2, std::ptr::null_mut());
        assert_eq!(out.fraction, 0.5);
        assert_eq!(out.hitgroup, 3);

        // startsolid старого cliptrace сохраняется после замены.
        cli.startsolid = qboolean::True;
        let mut tr3 = trace_t {
            allsolid: qboolean::True,
            fraction: 1.0,
            ..Default::default()
        };
        let out = world_combine_traces(&mut cli, &mut tr3, std::ptr::null_mut());
        assert!(out.startsolid.is_true());
        assert!(out.allsolid.is_true());
    }

    #[test]
    fn links_chain_ops() {
        unsafe {
            let head = Box::into_raw(Box::new(link_t::default()));
            let a = Box::into_raw(Box::new(link_t::default()));
            let b = Box::into_raw(Box::new(link_t::default()));
            clear_link(head);
            assert_eq!((*head).next, head);
            insert_link_before(a, head);
            insert_link_before(b, head);
            // head -> a -> b -> head
            assert_eq!((*head).next, a);
            assert_eq!((*a).next, b);
            assert_eq!((*b).next, head);
            assert_eq!((*head).prev, b);
            remove_link(a);
            assert_eq!((*head).next, b);
            assert_eq!((*b).prev, head);
            drop(Box::from_raw(head));
            drop(Box::from_raw(a));
            drop(Box::from_raw(b));
        }
    }

    #[test]
    fn box_plane_sides() {
        let emins = v(-10.0, -10.0, -10.0);
        let emaxs = v(10.0, 10.0, 10.0);
        // Плоскость x = 20: бокс целиком слева (dist2 < dist) => сторона 2.
        let p = mplane_t {
            normal: v(1.0, 0.0, 0.0),
            dist: 20.0,
            type_: 3,
            signbits: 0,
            pad: [0; 2],
        };
        assert_eq!(box_on_plane_side(&emins, &emaxs, &p), 2);
        // Плоскость x = -20: целиком справа => 1.
        let p2 = mplane_t {
            dist: -20.0,
            ..p
        };
        assert_eq!(box_on_plane_side(&emins, &emaxs, &p2), 1);
        // Плоскость x = 0 проходит сквозь бокс => 3.
        let p3 = mplane_t {
            dist: 0.0,
            ..p
        };
        assert_eq!(box_on_plane_side(&emins, &emaxs, &p3), 3);
        // Axial-быстрый путь макроса согласуется.
        let pa = mplane_t {
            dist: 20.0,
            type_: 0,
            ..p
        };
        assert_eq!(box_on_plane_side_macro(&emins, &emaxs, &pa), 2);
        let pa3 = mplane_t {
            dist: 0.0,
            type_: 2,
            ..p
        };
        assert_eq!(box_on_plane_side_macro(&emins, &emaxs, &pa3), 3);
        // Неизвестные signbits => dist1=dist2=0, как default-ветка C.
        let pz = mplane_t {
            dist: 5.0,
            signbits: 99,
            ..p
        };
        assert_eq!(box_on_plane_side(&emins, &emaxs, &pz), 2);
    }

    #[test]
    fn check_angles_macro() {
        assert!(check_angles(90.0));
        assert!(check_angles(180.7));
        assert!(check_angles(-270.0));
        assert!(!check_angles(45.0));
        assert!(!check_angles(91.0));
    }

    #[test]
    fn transform_aabb_identity_and_rotate() {
        let ident: matrix4x4 = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let (mn, mx) = transform_aabb(&ident, &v(-1.0, -2.0, -3.0), &v(4.0, 5.0, 6.0));
        assert_eq!(mn, v(-1.0, -2.0, -3.0));
        assert_eq!(mx, v(4.0, 5.0, 6.0));

        // Поворот на 90° вокруг Z: обратная простая = транспонированная,
        // x'=y, y'=-x по углам. (Translation-столбец в C не участвует:
        // DotProduct(vec3) берёт только первые 3 элемента строки.)
        let rot: matrix4x4 = [
            [0.0, -1.0, 0.0, 0.0],
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let (mn, mx) = transform_aabb(&rot, &v(-1.0, -2.0, -3.0), &v(4.0, 5.0, 6.0));
        assert_eq!(mn, v(-2.0, -4.0, -3.0));
        assert_eq!(mx, v(5.0, 1.0, 6.0));
    }

    fn one_plane_hull() -> LocalHull {
        // Плоскость x=0; спереди (x>0) SOLID, сзади EMPTY.
        LocalHull {
            clipnodes: vec![dclipnode_t {
                planenum: 0,
                children: [CONTENTS_SOLID as i16, CONTENTS_EMPTY as i16],
            }],
            planes: vec![mplane_t {
                normal: v(1.0, 0.0, 0.0),
                dist: 0.0,
                type_: 0,
                signbits: 0,
                pad: [0; 2],
            }],
            firstclipnode: 0,
            lastclipnode: 0,
            clip_mins: [0.0; 3],
            clip_maxs: [0.0; 3],
        }
    }

    #[test]
    fn hull_point_contents_walk() {
        let hull = one_plane_hull();
        assert_eq!(hull.hull_point_contents(0, &v(5.0, 0.0, 0.0)), CONTENTS_SOLID);
        assert_eq!(hull.hull_point_contents(0, &v(-5.0, 0.0, 0.0)), CONTENTS_EMPTY);
        assert_eq!(hull.hull_point_contents(CONTENTS_WATER, &[0.0; 3]), CONTENTS_WATER);
    }

    #[test]
    fn recursive_hull_hit_and_miss() {
        let hull = one_plane_hull();
        // Отрезок снаружи -> в solid: удар около x=0, нормаль развёрнута.
        let mut trace = trace_t {
            fraction: 1.0,
            ..Default::default()
        };
        let hit = sv_recursive_hull_check(
            &hull,
            0,
            0.0,
            1.0,
            &v(-10.0, 0.0, 0.0),
            &v(10.0, 0.0, 0.0),
            &mut trace,
        );
        assert!(!hit);
        assert!(trace.fraction > 0.49 && trace.fraction < 0.51, "frac={}", trace.fraction);
        assert!(trace.endpos[0] < 0.0 && trace.endpos[0] > -0.1, "endpos={:?}", trace.endpos);
        assert_eq!(trace.plane.normal, v(-1.0, 0.0, 0.0));
        assert!(trace.inopen.is_true());

        // Целиком снаружи: true, inopen.
        let mut trace = trace_t {
            fraction: 1.0,
            ..Default::default()
        };
        let ok = sv_recursive_hull_check(
            &hull,
            0,
            0.0,
            1.0,
            &v(-20.0, 0.0, 0.0),
            &v(-10.0, 0.0, 0.0),
            &mut trace,
        );
        assert!(ok);
        assert!(trace.inopen.is_true());
        assert_eq!(trace.fraction, 1.0);

        // Целиком внутри solid: startsolid через leaf-ветку.
        let mut trace = trace_t::default();
        let ok = sv_recursive_hull_check(
            &hull,
            0,
            0.0,
            1.0,
            &v(10.0, 0.0, 0.0),
            &v(20.0, 0.0, 0.0),
            &mut trace,
        );
        assert!(ok);
        assert!(trace.startsolid.is_true());
    }

    #[test]
    fn event_state_default_zeroed() {
        let st = event_state_t::default();
        assert_eq!(st.ei.len(), MAX_EVENT_QUEUE);
        assert_eq!(st.ei[0].index, 0);
        assert_eq!(st.ei[63].entity_index, 0);
        assert_eq!(FEVENT_ORIGIN, 1);
        assert_eq!(FEVENT_ANGLES, 2);
    }
}
