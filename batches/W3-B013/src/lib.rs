//! Порт `xash3d/engine/client/gl_refrag.c` (227 строк) — entity fragments:
//! нарезка entity по листьям мирового BSP (`R_AddEfrags` / `R_RemoveEfrags` /
//! `R_StoreEfrags`).
//!
//! C-указатели (`efrag_t*`, `mnode_t*`, `mleaf_t*`, `cl_entity_t*`) заменены
//! индексами в арены внутри [`Refrag`]: это даёт ту же граф-линковку
//! (`entnext`/`leafnext`/free-list), но без `unsafe` и с проверяемыми инвариантами.
//! Предусловия C-кода (в т.ч. `ent->efrag == NULL` перед добавлением и
//! ациклические списки) сохраняются как инварианты арен.
//!
//! GL-отрисовка (`CL_AddVisibleEntity` -> `R_AddEntity`) вынесена за трейт
//! [`VisibleEntitySink`] с нейтральным дефолтом (`false` — «не добавлено»,
//! как ложные ветки C); [`NullVisibleSink`] — пустая реализация поверх
//! дефолта; [`TodoVisibleSink`] — сохранённое имя PASS 1 с той же семантикой. Поверх отдельного
//! trait'а [`FragmentGlBackend`] есть [`RecordingFragmentGl`] (запись команд
//! для тестов без GPU) и [`RealFragmentGl`] — настоящий OpenGL через FFI в
//! libGL (`#[link(name = "GL")]`, стиль W3-B003 `RealGl`); их компонует
//! [`GlVisibleSink`] (push/translate → геометрия интегратора → pop).
//! Контекст GL крейт не создаёт — текущий, от интегратора. В самом
//! `gl_refrag.c`/`R_AddEntity` GL-вызовов нет (C только ставит entity в
//! списки), поэтому рисование меша остаётся швом интегратора за
//! геометрическим замыканием [`GlVisibleSink`].

#![allow(non_snake_case)]

use std::fmt;

// --- dedup: vec3_t (канон — mathlib.h) ---
pub type Vec3 = [f32; 3];

// --- dedup: CONTENTS_* (канон — common/const.h) ---
pub const CONTENTS_EMPTY: i32 = -1;
pub const CONTENTS_SOLID: i32 = -2;
pub const CONTENTS_WATER: i32 = -3;
pub const CONTENTS_SLIME: i32 = -4;
pub const CONTENTS_LAVA: i32 = -5;
pub const CONTENTS_SKY: i32 = -6;

/// `ET_FRAGMENTED` (common/entity_types.h:23) — BMODEL/SPRITE, разрезанный по BSP.
pub const ET_FRAGMENTED: i32 = 4;

/// `modtype_t` (common/com_model.h:38-45), значения сохранены.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum ModType {
    #[default]
    Bad = -1,
    Brush = 0,
    Sprite = 1,
    Alias = 2,
    Studio = 3,
}

impl ModType {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            -1 => Some(Self::Bad),
            0 => Some(Self::Brush),
            1 => Some(Self::Sprite),
            2 => Some(Self::Alias),
            3 => Some(Self::Studio),
            _ => None,
        }
    }
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

// --- dedup: mplane_t (канон — common/com_model.h:47-54; в C — shared
//     указатель на model->planes[], здесь плоскость копируется в узел) ---
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MPlane {
    pub normal: Vec3,
    pub dist: f32,
    /// C: `byte type` — ось для быстрого теста (0,1,2 — аксиальная; >=3 — общая).
    pub plane_type: u8,
    pub signbits: u8,
}

impl MPlane {
    pub const fn new(normal: Vec3, dist: f32, plane_type: u8, signbits: u8) -> Self {
        Self { normal, dist, plane_type, signbits }
    }
    /// Аксиальная плоскость вида `coord[axis] = dist` (нормаль = +axis).
    pub fn axial(axis: u8, dist: f32) -> Self {
        let mut normal = [0.0f32; 3];
        if (axis as usize) < 3 {
            normal[axis as usize] = 1.0;
        }
        Self { normal, dist, plane_type: axis, signbits: 0 }
    }
}

/// Общий случай `BoxOnPlaneSide` (engine/common/world.c:204-256).
/// Возвращает 1, 2 или 1+2=3 (straddle).
pub fn box_on_plane_side_general(emins: &Vec3, emaxs: &Vec3, p: &MPlane) -> i32 {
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

/// `BOX_ON_PLANE_SIDE` (common/mathlib.h:81-95): аксиальный быстрый путь при
/// `type < 3`, иначе [`box_on_plane_side_general`].
pub fn box_on_plane_side(emins: &Vec3, emaxs: &Vec3, p: &MPlane) -> i32 {
    if p.plane_type < 3 {
        let t = p.plane_type as usize;
        if p.dist <= emins[t] {
            1
        } else if p.dist >= emaxs[t] {
            2
        } else {
            3
        }
    } else {
        box_on_plane_side_general(emins, emaxs, p)
    }
}

// --- dedup: mnode_t/mleaf_t (канон — common/com_model.h:117-173). В C узел и
//     лист — одна структура с общим префиксом, лист определяется по
//     `contents < 0`; здесь один тип на обе роли ареной узлов. ---
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BspNode {
    /// 0 — внутренний узел; `< 0` — лист (вкл. [`CONTENTS_SOLID`]).
    pub contents: i32,
    /// Только для внутренних (`node->plane`); `None` у листьев.
    pub plane: Option<MPlane>,
    /// `children[0]` — front, `children[1]` — back (как `sides & 1` / `sides & 2`).
    pub children: [Option<usize>; 2],
    /// Только для листьев (`mleaf_t.efrags`): голова chain efrag'ов листа.
    pub efrags: Option<usize>,
}

impl BspNode {
    pub fn internal(plane: MPlane, front: usize, back: usize) -> Self {
        Self { contents: 0, plane: Some(plane), children: [Some(front), Some(back)], efrags: None }
    }
    pub fn leaf(contents: i32) -> Self {
        Self { contents, plane: None, children: [None, None], efrags: None }
    }
    pub fn is_leaf(&self) -> bool {
        self.contents < 0
    }
}

// --- dedup: efrag_t (канон — common/cl_entity.h:19-25) ---
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Efrag {
    /// Индекс узла-листа.
    pub leaf: Option<usize>,
    pub leafnext: Option<usize>,
    /// Индекс entity в [`Refrag`].
    pub entity: Option<usize>,
    pub entnext: Option<usize>,
}

// --- dedup: model_t (минимально нужное поле; канон — com_model.h) ---
#[derive(Clone, Debug, PartialEq)]
pub struct ModelInfo {
    pub kind: ModType,
    pub mins: Vec3,
    pub maxs: Vec3,
    /// Только для `mod_studio`: `(bbmin, bbmax)` из `pseqdesc[0]`
    /// (`Mod_Extradata` -> studiohdr->seqindex). `None` моделирует `!phdr`.
    pub studio_bounds: Option<(Vec3, Vec3)>,
}

impl ModelInfo {
    pub fn new(kind: ModType, mins: Vec3, maxs: Vec3) -> Self {
        Self { kind, mins, maxs, studio_bounds: None }
    }
    pub fn with_studio_bounds(mut self, bbmin: Vec3, bbmax: Vec3) -> Self {
        self.studio_bounds = Some((bbmin, bbmax));
        self
    }
}

// --- dedup: cl_entity_t (минимально нужные поля; канон — cl_entity.h:66-103) ---
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClEntity {
    pub origin: Vec3,
    pub model: Option<usize>,
    /// Голова chain (`ent->efrag`, связка через `entnext`).
    pub efrag: Option<usize>,
    /// `ent->topnode`: первый узел, разрезавший bmodel, или первый лист.
    pub topnode: Option<usize>,
    pub visframe: i32,
}

impl ClEntity {
    pub fn new(origin: Vec3, model: Option<usize>) -> Self {
        Self { origin, model, efrag: None, topnode: None, visframe: 0 }
    }
}

/// GL-сторона `R_StoreEfrags`: `CL_AddVisibleEntity(ent, ET_FRAGMENTED)`
/// (engine/client/cl_frame.c:530). Возврат `false` = entity не добавлена в
/// кадр (как возврат `false` из `CL_AddVisibleEntity`/`R_AddEntity`).
/// Дефолт нейтральный (`false`, стиль W3-B003): пустая реализация не паникует
/// и не помечает `visframe`.
pub trait VisibleEntitySink {
    fn add_visible_entity(&mut self, _ent: usize, _entity_type: i32) -> bool {
        false
    }
}

/// Пустой sink поверх нейтрального дефолта: ничего не добавляет, всегда
/// `false`. Интегратор с настоящим `R_AddEntity` его заменяет.
pub struct NullVisibleSink;

impl VisibleEntitySink for NullVisibleSink {}

/// Сохранённое имя PASS 1 (API не ломаем): раньше паниковал, теперь та же
/// нейтральная семантика, что у [`NullVisibleSink`] (`false` без паники).
pub struct TodoVisibleSink;

impl VisibleEntitySink for TodoVisibleSink {}

// ---- реальный GL-подсет для sink'а (стиль W3-B003 `RealGl`) ----

/// dedup: C `GLenum`.
pub type GlEnum = u32;
/// `GL_NO_ERROR`.
pub const GL_NO_ERROR: GlEnum = 0;

/// Записанная GL-команда [`RecordingFragmentGl`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FragmentGlCommand {
    PushMatrix,
    PopMatrix,
    Translatef(f32, f32, f32),
}

/// GL-операции вокруг геометрии фрагмента: стек матриц + ошибка. Дефолты
/// нейтральные (no-op / [`GL_NO_ERROR`], стиль W3-B003 `GlBackend`).
pub trait FragmentGlBackend {
    fn push_matrix(&mut self) {}
    fn pop_matrix(&mut self) {}
    fn translatef(&mut self, _x: f32, _y: f32, _z: f32) {}
    fn get_error(&mut self) -> GlEnum {
        GL_NO_ERROR
    }
}

/// Записывающий бэкенд: последовательность команд видна тестам без GPU.
#[derive(Debug, Default)]
pub struct RecordingFragmentGl {
    pub commands: Vec<FragmentGlCommand>,
}

impl FragmentGlBackend for RecordingFragmentGl {
    fn push_matrix(&mut self) {
        self.commands.push(FragmentGlCommand::PushMatrix);
    }
    fn pop_matrix(&mut self) {
        self.commands.push(FragmentGlCommand::PopMatrix);
    }
    fn translatef(&mut self, x: f32, y: f32, z: f32) {
        self.commands.push(FragmentGlCommand::Translatef(x, y, z));
    }
}

#[link(name = "GL")]
extern "C" {
    fn glPushMatrix();
    fn glPopMatrix();
    fn glTranslatef(x: f32, y: f32, z: f32);
    fn glGetError() -> GlEnum;
}

// glibc >= 2.34: dlopen/dlsym в libc (как в W3-B003).
extern "C" {
    fn dlopen(filename: *const std::ffi::c_char, flag: std::ffi::c_int) -> *mut std::ffi::c_void;
    fn dlsym(handle: *mut std::ffi::c_void, symbol: *const std::ffi::c_char) -> *mut std::ffi::c_void;
}

const RTLD_NOW: std::ffi::c_int = 2;
const RTLD_GLOBAL: std::ffi::c_int = 0x00100;

static LIBGL_HANDLE: std::sync::OnceLock<usize> = std::sync::OnceLock::new();

fn libgl_handle() -> *mut std::ffi::c_void {
    *LIBGL_HANDLE.get_or_init(|| unsafe {
        dlopen(b"libGL.so.1\0".as_ptr().cast(), RTLD_NOW | RTLD_GLOBAL) as usize
    }) as *mut std::ffi::c_void
}

/// Резолв символа из libGL.so.1 через dlopen/dlsym; `name` — NUL-terminated.
/// Null, если libGL/символ недоступны (без паники).
pub fn resolve_gl_symbol(name: &'static [u8]) -> *mut std::ffi::c_void {
    unsafe {
        let handle = libgl_handle();
        if handle.is_null() {
            return std::ptr::null_mut();
        }
        dlsym(handle, name.as_ptr().cast())
    }
}

/// Реальный GL-бэкенд: каждый метод — прямой вызов `gl*` в текущий контекст
/// (создаёт интегратор, крейт контекст не трогает). `get_error` — настоящий
/// `glGetError()`.
#[derive(Clone, Copy, Debug, Default)]
pub struct RealFragmentGl;

impl RealFragmentGl {
    pub fn new() -> Self {
        Self
    }
    /// `glGetError()` текущего контекста (0 = `GL_NO_ERROR`).
    pub fn get_error(&self) -> GlEnum {
        unsafe { glGetError() }
    }
}

impl FragmentGlBackend for RealFragmentGl {
    fn push_matrix(&mut self) {
        unsafe { glPushMatrix() }
    }
    fn pop_matrix(&mut self) {
        unsafe { glPopMatrix() }
    }
    fn translatef(&mut self, x: f32, y: f32, z: f32) {
        unsafe { glTranslatef(x, y, z) }
    }
    fn get_error(&mut self) -> GlEnum {
        unsafe { glGetError() }
    }
}

/// Алиас [`RealFragmentGl`] (имя realization-серии `RealRefragGl`).
pub type RealRefragGl = RealFragmentGl;

/// Sink, компонующий настоящий GL-трансформ с геометрией интегратора:
/// `push_matrix → translatef(origin[ent]) → draw_geometry(gl, ent) →
/// pop_matrix`, успех = геометрия нарисовалась и `get_error() == 0`.
/// `origins` — снимок origin'ов на кадр (интегратор пересобирает вместе с
/// efrag'ами). Не-`ET_FRAGMENTED` и отсутствующий origin — `false` без
/// GL-вызовов. Рисование меша (`R_Draw*` в gl_rmain.c) — замыкание
/// `draw_geometry` интегратора: в `ModelInfo` этого крейта меша нет.
pub struct GlVisibleSink<B, F>
where
    F: FnMut(&mut B, usize) -> bool,
{
    pub gl: B,
    origins: Vec<Vec3>,
    draw_geometry: F,
}

impl<B, F> GlVisibleSink<B, F>
where
    F: FnMut(&mut B, usize) -> bool,
{
    pub fn new(gl: B, origins: Vec<Vec3>, draw_geometry: F) -> Self {
        Self { gl, origins, draw_geometry }
    }
    pub fn gl(&self) -> &B {
        &self.gl
    }
    pub fn gl_mut(&mut self) -> &mut B {
        &mut self.gl
    }
}

impl<B, F> VisibleEntitySink for GlVisibleSink<B, F>
where
    B: FragmentGlBackend,
    F: FnMut(&mut B, usize) -> bool,
{
    fn add_visible_entity(&mut self, ent: usize, entity_type: i32) -> bool {
        if entity_type != ET_FRAGMENTED {
            return false;
        }
        let Some(origin) = self.origins.get(ent).copied() else {
            return false;
        };
        self.gl.push_matrix();
        self.gl.translatef(origin[0], origin[1], origin[2]);
        let drawn = (self.draw_geometry)(&mut self.gl, ent);
        self.gl.pop_matrix();
        drawn && self.gl.get_error() == GL_NO_ERROR
    }
}

/// Аналог `Host_Error("R_StoreEfrags: bad entity type %d")` (gl_refrag.c:222):
/// в C `Host_Error` не возвращается (longjmp), здесь — `Err`, проход обрывается.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadEntityType {
    pub efrag: usize,
    pub model_type: i32,
}

impl fmt::Display for BadEntityType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "R_StoreEfrags: bad entity type {} (efrag #{})", self.model_type, self.efrag)
    }
}
impl std::error::Error for BadEntityType {}

/// Контекст рекурсии `R_SplitEntityOnNode` — бывшие file-static'и
/// `r_addent`/`r_emins`/`r_emaxs`/`r_pefragtopnode`/`lastlink` (gl_refrag.c:33-36).
struct SplitCtx {
    add_ent: usize,
    emins: Vec3,
    emaxs: Vec3,
    topnode: Option<usize>,
    /// Хвост entity-chain == `*lastlink` на момент вставки (`lastlink` в C).
    ent_tail: Option<usize>,
    added: usize,
}

/// Состояние рефрага: арены узлов/efrag'ов/сущностей/моделей + free-list пула
/// efrag'ов (аналоги `cl.worldmodel`, `clgame.free_efrags`).
#[derive(Default)]
pub struct Refrag {
    nodes: Vec<BspNode>,
    efrags: Vec<Efrag>,
    free_efrags: Option<usize>,
    entities: Vec<ClEntity>,
    models: Vec<ModelInfo>,
    world_root: Option<usize>,
    /// Счётчик срабатываний `MsgDev(D_ERROR, "too many efrags!\n")`.
    pub too_many_efrags_count: usize,
}

impl Refrag {
    pub fn new() -> Self {
        Self::default()
    }

    /// Предварительно выделить пул efrag'ов в free-list (в C пул создаётся
    /// вне этого файла). Новые отрезки free-list дописываются в хвост.
    /// Возвращает число выделенных.
    pub fn init_efrag_pool(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        let mut ids = Vec::with_capacity(n);
        for _ in 0..n {
            ids.push(self.efrags.len());
            self.efrags.push(Efrag::default());
        }
        for w in ids.windows(2) {
            self.efrags[w[0]].entnext = Some(w[1]);
        }
        match self.free_efrags {
            None => self.free_efrags = Some(ids[0]),
            Some(head) => {
                let mut cur = head;
                while let Some(next) = self.efrags[cur].entnext {
                    cur = next;
                }
                self.efrags[cur].entnext = Some(ids[0]);
            }
        }
        n
    }

    pub fn add_model(&mut self, model: ModelInfo) -> usize {
        self.models.push(model);
        self.models.len() - 1
    }
    pub fn add_entity(&mut self, ent: ClEntity) -> usize {
        self.entities.push(ent);
        self.entities.len() - 1
    }
    pub fn add_node(&mut self, node: BspNode) -> usize {
        self.nodes.push(node);
        self.nodes.len() - 1
    }
    pub fn set_world_root(&mut self, root: Option<usize>) {
        self.world_root = root;
    }
    pub fn world_root(&self) -> Option<usize> {
        self.world_root
    }

    pub fn node(&self, idx: usize) -> &BspNode {
        &self.nodes[idx]
    }
    pub fn efrag(&self, idx: usize) -> &Efrag {
        &self.efrags[idx]
    }
    pub fn entity(&self, idx: usize) -> &ClEntity {
        &self.entities[idx]
    }
    pub fn entity_mut(&mut self, idx: usize) -> &mut ClEntity {
        &mut self.entities[idx]
    }
    pub fn model(&self, idx: usize) -> &ModelInfo {
        &self.models[idx]
    }

    pub fn free_efrag_count(&self) -> usize {
        let mut n = 0;
        let mut cur = self.free_efrags;
        while let Some(id) = cur {
            n += 1;
            cur = self.efrags[id].entnext;
        }
        n
    }

    /// Entity-chain в порядке `entnext` (порядок обхода листьев).
    pub fn entity_efrag_chain(&self, ent: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut cur = self.entities.get(ent).and_then(|e| e.efrag);
        while let Some(id) = cur {
            out.push(id);
            cur = self.efrags[id].entnext;
        }
        out
    }

    /// Leaf-chain в порядке `leafnext` (голова — последний вставленный).
    pub fn leaf_efrag_chain(&self, leaf: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut cur = self.nodes.get(leaf).and_then(|n| n.efrags);
        while let Some(id) = cur {
            out.push(id);
            cur = self.efrags[id].leafnext;
        }
        out
    }

    /// `R_RemoveEfrags` (gl_refrag.c:45-76): отцепить каждый efrag entity от
    /// листа и вернуть в free-list; `ent->efrag = NULL`. Поля освобождённого
    /// efrag'а не чистятся (как в C; перезапишутся при повторном использовании).
    pub fn r_remove_efrags(&mut self, ent: usize) {
        let Some(ent_ref) = self.entities.get(ent) else { return };
        let mut ef = ent_ref.efrag;
        while let Some(cur) = ef {
            if let Some(leaf_idx) = self.efrags[cur].leaf {
                // Поиск по leaf-списку через prev-связку (C: `prev = &...->leafnext`).
                let mut walk = self.nodes.get(leaf_idx).and_then(|n| n.efrags);
                let mut prev: Option<usize> = None;
                while let Some(w) = walk {
                    if w == cur {
                        let nxt = self.efrags[cur].leafnext;
                        match prev {
                            None => {
                                if let Some(node) = self.nodes.get_mut(leaf_idx) {
                                    node.efrags = nxt;
                                }
                            }
                            Some(p) => self.efrags[p].leafnext = nxt,
                        }
                        break;
                    }
                    prev = Some(w);
                    walk = self.efrags[w].leafnext;
                }
            }
            let next_ent = self.efrags[cur].entnext;
            self.efrags[cur].entnext = self.free_efrags;
            self.free_efrags = Some(cur);
            ef = next_ent;
        }
        if let Some(e) = self.entities.get_mut(ent) {
            e.efrag = None;
        }
    }

    /// `R_SplitEntityOnNode` (gl_refrag.c:83-138), рекурсия по индексам узлов.
    fn r_split_entity_on_node(&mut self, node_idx: usize, ctx: &mut SplitCtx) {
        let Some(node) = self.nodes.get(node_idx).cloned() else { return };
        if node.contents == CONTENTS_SOLID {
            return;
        }
        if node.contents < 0 {
            // Лист (кроме SOLID, отсечён выше).
            if ctx.topnode.is_none() {
                ctx.topnode = Some(node_idx);
            }
            let Some(ef) = self.free_efrags else {
                // MsgDev(D_ERROR, "too many efrags!\n"); в C — только return из
                // этого вызова, обход соседних поддеревьев продолжается.
                self.too_many_efrags_count += 1;
                return;
            };
            self.free_efrags = self.efrags[ef].entnext;
            self.efrags[ef].entity = Some(ctx.add_ent);
            // `*lastlink = ef; lastlink = &ef->entnext; ef->entnext = NULL;`
            match ctx.ent_tail {
                None => self.entities[ctx.add_ent].efrag = Some(ef),
                Some(tail) => self.efrags[tail].entnext = Some(ef),
            }
            ctx.ent_tail = Some(ef);
            self.efrags[ef].entnext = None;
            // Leaf-link: вставка в голову.
            self.efrags[ef].leaf = Some(node_idx);
            self.efrags[ef].leafnext = self.nodes[node_idx].efrags;
            self.nodes[node_idx].efrags = Some(ef);
            ctx.added += 1;
            return;
        }
        // Внутренний узел (NODE_MIXED).
        let Some(plane) = node.plane else { return };
        let sides = box_on_plane_side(&ctx.emins, &ctx.emaxs, &plane);
        if sides == 3 && ctx.topnode.is_none() {
            ctx.topnode = Some(node_idx);
        }
        if sides & 1 != 0 {
            if let Some(child) = node.children[0] {
                self.r_split_entity_on_node(child, ctx);
            }
        }
        if sides & 2 != 0 {
            if let Some(child) = node.children[1] {
                self.r_split_entity_on_node(child, ctx);
            }
        }
    }

    /// `R_AddEfrags` (gl_refrag.c:145-183). Возвращает число добавленных efrag'ов.
    ///
    /// Предусловие (как в C): у entity нет живых efrag'ов — иначе первый новый
    /// efrag перезапишет голову `ent->efrag` (поведение `lastlink = &ent->efrag`).
    /// Вызывающий обязан предварительно вызвать [`Self::r_remove_efrags`].
    pub fn r_add_efrags(&mut self, ent: usize) -> usize {
        let Some(ent_ref) = self.entities.get(ent) else { return 0 };
        let Some(model_idx) = ent_ref.model else { return 0 }; // `if (!ent->model) return;`
        let Some(model) = self.models.get(model_idx).cloned() else { return 0 };
        let origin = ent_ref.origin;

        // NOTE (C): bounds нельзя писать в model->mins/maxs — поэтому r_emins/r_emaxs.
        let (emins, emaxs) = if model.kind == ModType::Studio {
            // `phdr = Mod_Extradata(model); if (!phdr) return; pseqdesc[0]`
            let Some((bbmin, bbmax)) = model.studio_bounds else { return 0 };
            (
                [origin[0] + bbmin[0], origin[1] + bbmin[1], origin[2] + bbmin[2]],
                [origin[0] + bbmax[0], origin[1] + bbmax[1], origin[2] + bbmax[2]],
            )
        } else {
            (
                [origin[0] + model.mins[0], origin[1] + model.mins[1], origin[2] + model.mins[2]],
                [origin[0] + model.maxs[0], origin[1] + model.maxs[1], origin[2] + model.maxs[2]],
            )
        };

        // Нет мира — в C разыменование `cl.worldmodel->nodes`; здесь безопасный
        // no-op, `ent->topnode` не трогаем (как ранний return студийной ветки).
        let Some(root) = self.world_root else { return 0 };

        let mut ctx = SplitCtx { add_ent: ent, emins, emaxs, topnode: None, ent_tail: None, added: 0 };
        self.r_split_entity_on_node(root, &mut ctx);
        let added = ctx.added;
        self.entities[ent].topnode = ctx.topnode;
        added
    }

    /// `R_StoreEfrags` (gl_refrag.c:191-226): пройти leaf-chain с головы `head`
    /// (в C — `efrag_t **`), для каждого efrag'а с новым `visframe` вызвать sink
    /// с `ET_FRAGMENTED`. Возвращает число обработанных efrag'ов.
    ///
    /// `mod_bad`/битый entity/model => [`BadEntityType`] вместо `Host_Error`
    /// (проход обрывается там же, где в C не возвращался из `Host_Error`).
    pub fn r_store_efrags(
        &mut self,
        mut head: Option<usize>,
        framecount: i32,
        sink: &mut dyn VisibleEntitySink,
    ) -> Result<usize, BadEntityType> {
        let mut visited = 0usize;
        while let Some(pefrag) = head {
            // `pent = pefrag->entity; clmodel = pent->model;` (в C без null-check)
            let ent_idx = self.efrags.get(pefrag).and_then(|e| e.entity);
            let ent_idx = match ent_idx {
                Some(i) => i,
                None => return Err(BadEntityType { efrag: pefrag, model_type: ModType::Bad.as_i32() }),
            };
            let model_idx = self.entities.get(ent_idx).and_then(|e| e.model);
            let kind = model_idx.and_then(|m| self.models.get(m)).map(|m| m.kind);
            let Some(kind) = kind else {
                return Err(BadEntityType { efrag: pefrag, model_type: ModType::Bad.as_i32() });
            };
            match kind {
                ModType::Alias | ModType::Brush | ModType::Studio | ModType::Sprite => {
                    if self.entities[ent_idx].visframe != framecount
                        && sink.add_visible_entity(ent_idx, ET_FRAGMENTED)
                    {
                        // «mark that we've recorded this entity for this frame»
                        self.entities[ent_idx].visframe = framecount;
                    }
                    visited += 1;
                    head = self.efrags[pefrag].leafnext;
                }
                ModType::Bad => {
                    return Err(BadEntityType { efrag: pefrag, model_type: kind.as_i32() });
                }
            }
        }
        Ok(visited)
    }

    // --- C-имена (тонкие обёртки) ---
    pub fn R_RemoveEfrags(&mut self, ent: usize) {
        self.r_remove_efrags(ent)
    }
    pub fn R_AddEfrags(&mut self, ent: usize) -> usize {
        self.r_add_efrags(ent)
    }
    pub fn R_StoreEfrags(
        &mut self,
        head: Option<usize>,
        framecount: i32,
        sink: &mut dyn VisibleEntitySink,
    ) -> Result<usize, BadEntityType> {
        self.r_store_efrags(head, framecount, sink)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct RecSink {
        calls: Vec<(usize, i32)>,
        ret: bool,
    }
    impl RecSink {
        fn new(ret: bool) -> Self {
            Self { calls: Vec::new(), ret }
        }
    }
    impl VisibleEntitySink for RecSink {
        fn add_visible_entity(&mut self, ent: usize, entity_type: i32) -> bool {
            self.calls.push((ent, entity_type));
            self.ret
        }
    }

    /// Корень (x=0) + два листа; возвращает (world, root, front_leaf, back_leaf).
    fn two_leaves(pool: usize) -> (Refrag, usize, usize, usize) {
        let mut w = Refrag::new();
        w.init_efrag_pool(pool);
        let front = w.add_node(BspNode::leaf(CONTENTS_EMPTY));
        let back = w.add_node(BspNode::leaf(CONTENTS_EMPTY));
        let root = w.add_node(BspNode::internal(MPlane::axial(0, 0.0), front, back));
        w.set_world_root(Some(root));
        (w, root, front, back)
    }

    fn brush_entity(w: &mut Refrag, origin: Vec3, mins: Vec3, maxs: Vec3) -> usize {
        let m = w.add_model(ModelInfo::new(ModType::Brush, mins, maxs));
        w.add_entity(ClEntity::new(origin, Some(m)))
    }

    #[test]
    fn box_on_plane_side_axial() {
        let p = MPlane::axial(0, 0.0); // x = 0
        assert_eq!(box_on_plane_side(&[-10.0, 0.0, 0.0], &[-1.0, 0.0, 0.0], &p), 2);
        assert_eq!(box_on_plane_side(&[1.0, 0.0, 0.0], &[10.0, 0.0, 0.0], &p), 1);
        assert_eq!(box_on_plane_side(&[-1.0, 0.0, 0.0], &[1.0, 0.0, 0.0], &p), 3);
        // Границы макросa: dist <= emins -> 1; dist >= emaxs -> 2.
        assert_eq!(box_on_plane_side(&[0.0, 0.0, 0.0], &[10.0, 0.0, 0.0], &p), 1);
        assert_eq!(box_on_plane_side(&[-10.0, 0.0, 0.0], &[0.0, 0.0, 0.0], &p), 2);
    }

    #[test]
    fn box_on_plane_side_general_signbits() {
        // type>=3 -> общий путь; signbits=0: dist1=dot(maxs), dist2=dot(mins).
        let p0 = MPlane::new([1.0, 0.0, 0.0], 0.0, 3, 0);
        assert_eq!(box_on_plane_side(&[1.0, 0.0, 0.0], &[10.0, 0.0, 0.0], &p0), 1);
        assert_eq!(box_on_plane_side(&[-10.0, 0.0, 0.0], &[-1.0, 0.0, 0.0], &p0), 2);
        assert_eq!(box_on_plane_side(&[-1.0, 0.0, 0.0], &[1.0, 0.0, 0.0], &p0), 3);
        // signbits=7 согласована с нормалью (-1,0,0): dist1=dot(mins),
        // dist2=dot(maxs); стороны взаимно обращены относительно p0.
        let p7 = MPlane::new([-1.0, 0.0, 0.0], 0.0, 3, 7);
        assert_eq!(box_on_plane_side(&[1.0, 0.0, 0.0], &[10.0, 0.0, 0.0], &p7), 2);
        assert_eq!(box_on_plane_side(&[-10.0, 0.0, 0.0], &[-1.0, 0.0, 0.0], &p7), 1);
        assert_eq!(box_on_plane_side(&[-1.0, 0.0, 0.0], &[1.0, 0.0, 0.0], &p7), 3);
    }

    #[test]
    fn split_straddling_box_touches_both_leaves() {
        let (mut w, root, front, back) = two_leaves(4);
        let ent = brush_entity(&mut w, [0.0, 0.0, 0.0], [-5.0; 3], [5.0; 3]);
        assert_eq!(w.r_add_efrags(ent), 2);
        let chain = w.entity_efrag_chain(ent);
        assert_eq!(chain.len(), 2);
        // Порядок entity-chain = порядок обхода: front, затем back.
        assert_eq!(w.efrag(chain[0]).leaf, Some(front));
        assert_eq!(w.efrag(chain[1]).leaf, Some(back));
        assert_eq!(w.efrag(chain[0]).entity, Some(ent));
        assert_eq!(w.efrag(chain[0]).entnext, Some(chain[1]));
        assert_eq!(w.efrag(chain[1]).entnext, None);
        // Каждый лист держит свой efrag в голове.
        assert_eq!(w.leaf_efrag_chain(front), vec![chain[0]]);
        assert_eq!(w.leaf_efrag_chain(back), vec![chain[1]]);
        // sides==3 на корне -> topnode = корень (первый сплиттер).
        assert_eq!(w.entity(ent).topnode, Some(root));
        assert_eq!(w.free_efrag_count(), 2);
    }

    #[test]
    fn split_one_sided_box_topnode_is_leaf() {
        let (mut w, _root, front, back) = two_leaves(4);
        // Бокс целиком в front (x>=1): sides=1 на корне, topnode не ставится
        // до листа, поэтому topnode = сам лист (особенность C).
        let ent = brush_entity(&mut w, [0.0, 0.0, 0.0], [1.0, -5.0, -5.0], [10.0, 5.0, 5.0]);
        assert_eq!(w.r_add_efrags(ent), 1);
        assert_eq!(w.leaf_efrag_chain(front).len(), 1);
        assert!(w.leaf_efrag_chain(back).is_empty());
        assert_eq!(w.entity(ent).topnode, Some(front));
    }

    #[test]
    fn split_skips_solid_leaf() {
        let mut w = Refrag::new();
        w.init_efrag_pool(4);
        let solid = w.add_node(BspNode::leaf(CONTENTS_SOLID));
        let empty = w.add_node(BspNode::leaf(CONTENTS_EMPTY));
        let root = w.add_node(BspNode::internal(MPlane::axial(0, 0.0), solid, empty));
        w.set_world_root(Some(root));
        let ent = brush_entity(&mut w, [0.0; 3], [-5.0; 3], [5.0; 3]);
        assert_eq!(w.r_add_efrags(ent), 1);
        assert!(w.leaf_efrag_chain(solid).is_empty());
        assert_eq!(w.leaf_efrag_chain(empty).len(), 1);
        // sides==3 на корне ставит topnode=корень до рекурсии.
        assert_eq!(w.entity(ent).topnode, Some(root));
    }

    #[test]
    fn split_water_leaf_is_a_leaf() {
        // contents<0 (кроме SOLID) — лист: WATER тоже получает efrag.
        let mut w = Refrag::new();
        w.init_efrag_pool(2);
        let leaf = w.add_node(BspNode::leaf(CONTENTS_WATER));
        w.set_world_root(Some(leaf));
        let ent = brush_entity(&mut w, [0.0; 3], [-1.0; 3], [1.0; 3]);
        assert_eq!(w.r_add_efrags(ent), 1);
        assert_eq!(w.entity(ent).topnode, Some(leaf));
    }

    #[test]
    fn pool_exhaustion_counts_overflow_and_continues() {
        let (mut w, _root, front, back) = two_leaves(1);
        let ent = brush_entity(&mut w, [0.0; 3], [-5.0; 3], [5.0; 3]);
        assert_eq!(w.r_add_efrags(ent), 1);
        assert_eq!(w.leaf_efrag_chain(front).len(), 1);
        // Второй лист: пул пуст -> MsgDev("too many efrags!"), return из вызова.
        assert!(w.leaf_efrag_chain(back).is_empty());
        assert_eq!(w.too_many_efrags_count, 1);
        assert_eq!(w.free_efrag_count(), 0);
    }

    #[test]
    fn remove_efrags_unlinks_from_leaves_and_frees() {
        let (mut w, _root, front, back) = two_leaves(4);
        let ent = brush_entity(&mut w, [0.0; 3], [-5.0; 3], [5.0; 3]);
        assert_eq!(w.r_add_efrags(ent), 2);
        w.r_remove_efrags(ent);
        assert_eq!(w.entity(ent).efrag, None);
        assert!(w.leaf_efrag_chain(front).is_empty());
        assert!(w.leaf_efrag_chain(back).is_empty());
        assert_eq!(w.free_efrag_count(), 4);
        // Повторное добавление переиспользует пул.
        assert_eq!(w.r_add_efrags(ent), 2);
        assert_eq!(w.entity_efrag_chain(ent).len(), 2);
    }

    #[test]
    fn remove_efrags_unlinks_middle_of_leaf_chain() {
        // Один лист = корень; две entity в нём: голова листа — последняя (B).
        let mut w = Refrag::new();
        w.init_efrag_pool(4);
        let leaf = w.add_node(BspNode::leaf(CONTENTS_EMPTY));
        w.set_world_root(Some(leaf));
        let a = brush_entity(&mut w, [0.0; 3], [-1.0; 3], [1.0; 3]);
        let b = brush_entity(&mut w, [0.0; 3], [-1.0; 3], [1.0; 3]);
        w.r_add_efrags(a);
        w.r_add_efrags(b);
        let a_ef = w.entity_efrag_chain(a)[0];
        let b_ef = w.entity_efrag_chain(b)[0];
        assert_eq!(w.leaf_efrag_chain(leaf), vec![b_ef, a_ef]);
        // Удаляем A (хвост leaf-списка): prev-линковка чинит B->leafnext.
        w.r_remove_efrags(a);
        assert_eq!(w.leaf_efrag_chain(leaf), vec![b_ef]);
        // Удаляем B (голова): лист пуст.
        w.r_remove_efrags(b);
        assert!(w.leaf_efrag_chain(leaf).is_empty());
        assert_eq!(w.free_efrag_count(), 4);
    }

    #[test]
    fn studio_bounds_used_instead_of_model_mins() {
        let (mut w, _root, front, back) = two_leaves(4);
        // model.mins/maxs огромные (коснулись бы обоих листьев), но студийный
        // bb вокруг origin=[10,0,0] целиком в front.
        let m = w.add_model(
            ModelInfo::new(ModType::Studio, [-100.0; 3], [100.0; 3])
                .with_studio_bounds([-1.0; 3], [1.0; 3]),
        );
        let ent = w.add_entity(ClEntity::new([10.0, 0.0, 0.0], Some(m)));
        assert_eq!(w.r_add_efrags(ent), 1);
        assert_eq!(w.leaf_efrag_chain(front).len(), 1);
        assert!(w.leaf_efrag_chain(back).is_empty());
    }

    #[test]
    fn studio_without_extradata_early_return_keeps_topnode() {
        let (mut w, root, _front, _back) = two_leaves(4);
        let m = w.add_model(ModelInfo::new(ModType::Studio, [-100.0; 3], [100.0; 3]));
        let ent = w.add_entity(ClEntity::new([0.0; 3], Some(m)));
        w.entity_mut(ent).topnode = Some(root); // sentinel
        assert_eq!(w.r_add_efrags(ent), 0);
        // C: `if (!phdr) return;` до сплита — topnode entity не перезаписан.
        assert_eq!(w.entity(ent).topnode, Some(root));
        assert_eq!(w.free_efrag_count(), 4);
    }

    #[test]
    fn no_model_is_noop() {
        let (mut w, _root, front, _back) = two_leaves(2);
        let ent = w.add_entity(ClEntity::new([0.0; 3], None));
        assert_eq!(w.r_add_efrags(ent), 0);
        assert!(w.leaf_efrag_chain(front).is_empty());
        // remove несуществующей entity — тоже no-op.
        w.r_remove_efrags(999);
    }

    #[test]
    fn store_efrags_marks_visframe_once_per_frame() {
        let (mut w, _root, front, back) = two_leaves(4);
        let ent = brush_entity(&mut w, [0.0; 3], [-5.0; 3], [5.0; 3]);
        w.r_add_efrags(ent);
        let mut sink = RecSink::new(true);
        let head_f = w.node(front).efrags;
        assert_eq!(w.r_store_efrags(head_f, 7, &mut sink), Ok(1));
        assert_eq!(sink.calls, vec![(ent, ET_FRAGMENTED)]);
        assert_eq!(w.entity(ent).visframe, 7);
        // Второй лист в том же кадре: visframe совпадает — sink не дёргается.
        let head_b = w.node(back).efrags;
        assert_eq!(w.r_store_efrags(head_b, 7, &mut sink), Ok(1));
        assert_eq!(sink.calls.len(), 1);
        // Следующий кадр — снова вызов.
        assert_eq!(w.r_store_efrags(head_b, 8, &mut sink), Ok(1));
        assert_eq!(sink.calls.len(), 2);
        assert_eq!(w.entity(ent).visframe, 8);
    }

    #[test]
    fn store_efrags_sink_false_does_not_mark() {
        let (mut w, _root, front, back) = two_leaves(4);
        let ent = brush_entity(&mut w, [0.0; 3], [-5.0; 3], [5.0; 3]);
        w.r_add_efrags(ent);
        let mut sink = RecSink::new(false);
        assert_eq!(w.r_store_efrags(w.node(front).efrags, 3, &mut sink), Ok(1));
        assert_eq!(w.entity(ent).visframe, 0);
        // Не помечена -> второй лист попытается ещё раз.
        assert_eq!(w.r_store_efrags(w.node(back).efrags, 3, &mut sink), Ok(1));
        assert_eq!(sink.calls.len(), 2);
    }

    #[test]
    fn store_efrags_bad_model_type_errors() {
        let mut w = Refrag::new();
        w.init_efrag_pool(2);
        let leaf = w.add_node(BspNode::leaf(CONTENTS_EMPTY));
        w.set_world_root(Some(leaf));
        let m = w.add_model(ModelInfo::new(ModType::Bad, [-1.0; 3], [1.0; 3]));
        let ent = w.add_entity(ClEntity::new([0.0; 3], Some(m)));
        // R_AddEfrags тип не проверяет (Bad — не Studio, берутся mins/maxs).
        assert_eq!(w.r_add_efrags(ent), 1);
        let mut sink = RecSink::new(true);
        let head = w.node(leaf).efrags;
        let err = w.r_store_efrags(head, 1, &mut sink).unwrap_err();
        assert_eq!(err.model_type, ModType::Bad.as_i32());
        assert!(sink.calls.is_empty());
        // Пустой список — Ok(0).
        assert_eq!(w.r_store_efrags(None, 1, &mut sink), Ok(0));
    }

    #[test]
    fn null_and_todo_alias_sinks_are_neutral_false() {
        struct NoopSink;
        impl VisibleEntitySink for NoopSink {}
        let mut noop = NoopSink;
        assert!(!noop.add_visible_entity(0, ET_FRAGMENTED));
        let mut null = NullVisibleSink;
        assert!(!null.add_visible_entity(0, ET_FRAGMENTED));
        // Алиас PASS 1 сохранён и ведёт себя так же нейтрально, без паники.
        let mut todo = TodoVisibleSink;
        assert!(!todo.add_visible_entity(0, ET_FRAGMENTED));
        // Через R_StoreEfrags: visited считается, visframe не помечается.
        let (mut w, _root, front, _back) = two_leaves(2);
        let ent = brush_entity(&mut w, [0.0; 3], [1.0, -1.0, -1.0], [2.0, 1.0, 1.0]);
        assert_eq!(w.r_add_efrags(ent), 1);
        assert_eq!(w.r_store_efrags(w.node(front).efrags, 5, &mut null), Ok(1));
        assert_eq!(w.entity(ent).visframe, 0);
    }

    #[test]
    fn gl_visible_sink_push_translate_draw_pop() {
        use std::cell::RefCell;
        use std::rc::Rc;
        let drawn: Rc<RefCell<Vec<usize>>> = Rc::new(RefCell::new(Vec::new()));
        let seen = Rc::clone(&drawn);
        let mut sink = GlVisibleSink::new(
            RecordingFragmentGl::default(),
            vec![[10.0, 20.0, 30.0]],
            move |_gl: &mut RecordingFragmentGl, ent: usize| {
                seen.borrow_mut().push(ent);
                true
            },
        );
        assert!(sink.add_visible_entity(0, ET_FRAGMENTED));
        assert_eq!(*drawn.borrow(), vec![0]);
        assert_eq!(
            sink.gl().commands,
            vec![
                FragmentGlCommand::PushMatrix,
                FragmentGlCommand::Translatef(10.0, 20.0, 30.0),
                FragmentGlCommand::PopMatrix,
            ]
        );
        // Не тот тип / нет origin — false без GL-вызовов.
        sink.gl_mut().commands.clear();
        assert!(!sink.add_visible_entity(0, 0));
        assert!(!sink.add_visible_entity(99, ET_FRAGMENTED));
        assert!(sink.gl().commands.is_empty());
        // Геометрия вернула false — pop всё равно выполнен, итог false.
        let mut sink2 = GlVisibleSink::new(
            RecordingFragmentGl::default(),
            vec![[1.0, 2.0, 3.0]],
            |_gl: &mut RecordingFragmentGl, _ent: usize| false,
        );
        assert!(!sink2.add_visible_entity(0, ET_FRAGMENTED));
        assert_eq!(
            sink2.gl().commands,
            vec![
                FragmentGlCommand::PushMatrix,
                FragmentGlCommand::Translatef(1.0, 2.0, 3.0),
                FragmentGlCommand::PopMatrix,
            ]
        );
        // Нейтральные дефолты бэкенда.
        struct NoopGl;
        impl FragmentGlBackend for NoopGl {}
        let mut noop_gl = NoopGl;
        noop_gl.push_matrix();
        noop_gl.translatef(1.0, 2.0, 3.0);
        noop_gl.pop_matrix();
        assert_eq!(noop_gl.get_error(), GL_NO_ERROR);
    }

    #[test]
    fn real_gl_symbols_exist_and_recording_maps() {
        for name in [
            &b"glPushMatrix\0"[..],
            &b"glPopMatrix\0"[..],
            &b"glTranslatef\0"[..],
            &b"glGetError\0"[..],
        ] {
            assert!(
                !resolve_gl_symbol(name).is_null(),
                "libGL.so.1 не экспортирует {}",
                std::str::from_utf8(&name[..name.len() - 1]).unwrap()
            );
        }
        // Конструктор RealGl не дёргает GL (контекста в тесте нет).
        let _g = RealFragmentGl::new();
        let mut rec = RecordingFragmentGl::default();
        rec.push_matrix();
        rec.translatef(1.0, 2.0, 3.0);
        rec.pop_matrix();
        assert_eq!(rec.get_error(), GL_NO_ERROR);
        assert_eq!(!libgl_handle().is_null(), !resolve_gl_symbol(b"glGetError\0").is_null());
    }

    #[test]
    fn c_name_aliases_work() {
        let (mut w, _root, front, _back) = two_leaves(2);
        let ent = brush_entity(&mut w, [0.0; 3], [1.0, -1.0, -1.0], [2.0, 1.0, 1.0]);
        assert_eq!(w.R_AddEfrags(ent), 1);
        let mut sink = RecSink::new(true);
        assert_eq!(w.R_StoreEfrags(w.node(front).efrags, 1, &mut sink), Ok(1));
        w.R_RemoveEfrags(ent);
        assert!(w.leaf_efrag_chain(front).is_empty());
    }
}
