use std::cell::{Cell, RefCell};

use w1_b047::*;

// ---------- fake world ----------

#[derive(Clone, Copy)]
struct CustomSpec {
    fraction: f32,
    allsolid: Option<bool>,
    normal: Vec3,
    dist: f32,
}

#[derive(Default)]
struct FakeWorld {
    studio: Vec<Hull>,
    hitgroups: Vec<i32>,
    custom: Option<CustomSpec>,
    transform_aabb: bool,
    studio_size: RefCell<Option<Vec3>>,
    studio_calls: Cell<usize>,
}

impl PmWorld for FakeWorld {
    fn studio_hulls(&self, _pe: &PhysEnt, size: Vec3) -> Vec<Hull> {
        self.studio_calls.set(self.studio_calls.get() + 1);
        *self.studio_size.borrow_mut() = Some(size);
        self.studio.clone()
    }
    fn hitgroup_for_studio_hull(&self, index: i32) -> i32 {
        self.hitgroups[index as usize]
    }
    fn clip_custom(
        &self,
        _server: bool,
        _pe: &PhysEnt,
        _start: Vec3,
        _mins: Vec3,
        _maxs: Vec3,
        _end: Vec3,
        trace: &mut PmTrace,
    ) {
        if let Some(c) = &self.custom {
            trace.fraction = c.fraction;
            if let Some(a) = c.allsolid {
                trace.allsolid = a;
            }
            trace.plane.normal = c.normal;
            trace.plane.dist = c.dist;
        }
    }
    fn transform_trace_aabb(&self) -> bool {
        self.transform_aabb
    }
}

// ---------- helpers ----------

fn approx(a: f32, b: f32, tol: f32) {
    assert!((a - b).abs() <= tol, "{a} !~= {b} (tol {tol})");
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Point-hull playermove: все слоты нулевые.
fn pm_point() -> PlayerMove {
    PlayerMove { usehull: 2, ..Default::default() }
}

/// Обычный hull игрока в слоте 0: ±16, ±16, -36..36.
fn pm_hull0() -> PlayerMove {
    let mut pm = PlayerMove { usehull: 0, ..Default::default() };
    pm.player_mins[0] = v(-16.0, -16.0, -36.0);
    pm.player_maxs[0] = v(16.0, 16.0, 36.0);
    pm
}

fn box_ent(mins: Vec3, maxs: Vec3, origin: Vec3) -> PhysEnt {
    PhysEnt { mins, maxs, origin, solid: SOLID_BBOX, ..Default::default() }
}

/// BSP-сущность: все 4 hull'а — один и тот же box (clip_mins оставлен
/// нулевым, как его ставит hull_for_box в C-статике), origin задан снаружи.
fn bsp_ent(box_mins: Vec3, box_maxs: Vec3, origin: Vec3, flags: i32, solid: i32) -> PhysEnt {
    let hull = hull_for_box(box_mins, box_maxs);
    PhysEnt {
        origin,
        solid,
        model: Some(BspModel { hulls: vec![hull.clone(), hull.clone(), hull.clone(), hull], flags }),
        ..Default::default()
    }
}

fn trace_preset(end: Vec3) -> PmTrace {
    // как ставит вызывающий код в C перед PM_RecursiveHullCheck
    let mut t = PmTrace::default();
    t.endpos = end;
    t.allsolid = true;
    t.fraction = 1.0;
    t
}

// ---------- box hull structure ----------

#[test]
fn init_box_hull_structure() {
    let hull = init_box_hull();
    assert_eq!(hull.first_clipnode, 0);
    assert_eq!(hull.last_clipnode, 5);
    assert_eq!(hull.clip_mins, Vec3::ZERO);
    assert_eq!(hull.clip_maxs, Vec3::ZERO);
    // children: [side^0, side^1] по C; side = i&1, children[side]=EMPTY
    let expect_children: [[i32; 2]; 6] = [
        [CONTENTS_EMPTY, 1],
        [2, CONTENTS_EMPTY],
        [CONTENTS_EMPTY, 3],
        [4, CONTENTS_EMPTY],
        [CONTENTS_EMPTY, 5],
        [CONTENTS_SOLID, CONTENTS_EMPTY],
    ];
    for i in 0..6 {
        assert_eq!(hull.clipnodes[i].planenum, i as i32);
        assert_eq!(hull.clipnodes[i].children, expect_children[i], "node {i}");
        assert_eq!(hull.planes[i].typ, (i >> 1) as u8);
        let mut n = [0.0f32; 3];
        n[i >> 1] = 1.0;
        assert_eq!(hull.planes[i].normal, Vec3::new(n[0], n[1], n[2]));
        assert_eq!(hull.planes[i].dist, 0.0);
    }
    // Pmove_Init == PM_InitBoxHull
    assert_eq!(pmove_init(), hull);
}

#[test]
fn hull_for_box_dists_and_contents() {
    let hull = hull_for_box(v(-10.0, -20.0, -30.0), v(10.0, 20.0, 30.0));
    let dists: Vec<f32> = hull.planes.iter().map(|p| p.dist).collect();
    assert_eq!(dists, vec![10.0, -10.0, 20.0, -20.0, 30.0, -30.0]);

    assert_eq!(hull_point_contents(Some(&hull), 0, v(0.0, 0.0, 0.0)), CONTENTS_SOLID);
    assert_eq!(hull_point_contents(Some(&hull), 0, v(9.0, 19.0, 29.0)), CONTENTS_SOLID);
    assert_eq!(hull_point_contents(Some(&hull), 0, v(-9.0, -19.0, -29.0)), CONTENTS_SOLID);
    // снаружи за каждой гранью — EMPTY
    assert_eq!(hull_point_contents(Some(&hull), 0, v(11.0, 0.0, 0.0)), CONTENTS_EMPTY);
    assert_eq!(hull_point_contents(Some(&hull), 0, v(-11.0, 0.0, 0.0)), CONTENTS_EMPTY);
    assert_eq!(hull_point_contents(Some(&hull), 0, v(0.0, 21.0, 0.0)), CONTENTS_EMPTY);
    assert_eq!(hull_point_contents(Some(&hull), 0, v(0.0, -21.0, 0.0)), CONTENTS_EMPTY);
    assert_eq!(hull_point_contents(Some(&hull), 0, v(0.0, 0.0, 31.0)), CONTENTS_EMPTY);
    assert_eq!(hull_point_contents(Some(&hull), 0, v(0.0, 0.0, -31.0)), CONTENTS_EMPTY);
    // граница max-грани: diff == 0 -> children[0] = EMPTY (C: PlaneDiff < 0)
    assert_eq!(hull_point_contents(Some(&hull), 0, v(10.0, 0.0, 0.0)), CONTENTS_EMPTY);
    // граница min-грани: diff == 0 -> children[0] = дальше внутрь = SOLID
    assert_eq!(hull_point_contents(Some(&hull), 0, v(-10.0, 0.0, 0.0)), CONTENTS_SOLID);
    // фантомный hull
    assert_eq!(hull_point_contents(None, 0, v(0.0, 0.0, 0.0)), CONTENTS_NONE);
    assert_eq!(hull_point_contents(Some(&Hull::empty()), 0, v(0.0, 0.0, 0.0)), CONTENTS_NONE);
}

#[test]
fn plane_diff_axial_and_any() {
    let axial = MPlane { normal: v(9.0, 9.0, 9.0), dist: 5.0, typ: 1 };
    approx(axial.plane_diff(v(0.0, 7.0, 0.0)), 2.0, 1e-6);
    let any = MPlane { normal: v(0.6, 0.8, 0.0), dist: 10.0, typ: 3 };
    approx(any.plane_diff(v(10.0, 0.0, 0.0)), -4.0, 1e-6);
    approx(any.plane_diff(v(0.0, 12.5, 0.0)), 0.0, 1e-6);
}

// ---------- recursive hull check ----------

#[test]
fn recursive_miss_inopen() {
    let hull = hull_for_box(v(-10.0, -10.0, -10.0), v(10.0, 10.0, 10.0));
    let mut tr = trace_preset(v(20.0, 30.0, 0.0));
    let r = recursive_hull_check(&hull, 0, 0.0, 1.0, v(-20.0, 30.0, 0.0), v(20.0, 30.0, 0.0), &mut tr);
    assert!(r);
    assert!(tr.inopen);
    assert!(!tr.inwater);
    assert!(!tr.allsolid);
    assert!(!tr.startsolid);
    assert_eq!(tr.fraction, 1.0);
}

#[test]
fn recursive_hit_from_minus_x() {
    let hull = hull_for_box(v(-10.0, -10.0, -10.0), v(10.0, 10.0, 10.0));
    let mut tr = trace_preset(v(20.0, 0.0, 0.0));
    let r = recursive_hull_check(&hull, 0, 0.0, 1.0, v(-20.0, 0.0, 0.0), v(20.0, 0.0, 0.0), &mut tr);
    assert!(!r);
    // грань x=-10 на отрезке -20..20 — доля 0.25, минус epsilon-откат
    assert!((0.24..0.26).contains(&tr.fraction), "fraction {}", tr.fraction);
    assert!((-10.2..-9.8).contains(&tr.endpos.x), "endpos {:?}", tr.endpos);
    assert_eq!(tr.plane.normal, v(-1.0, 0.0, 0.0));
    approx(tr.plane.dist, 10.0, 0.2);
}

#[test]
fn recursive_hit_from_plus_x() {
    let hull = hull_for_box(v(-10.0, -10.0, -10.0), v(10.0, 10.0, 10.0));
    let mut tr = trace_preset(v(-20.0, 0.0, 0.0));
    let r = recursive_hull_check(&hull, 0, 0.0, 1.0, v(20.0, 0.0, 0.0), v(-20.0, 0.0, 0.0), &mut tr);
    assert!(!r);
    assert!((0.24..0.26).contains(&tr.fraction), "fraction {}", tr.fraction);
    assert!((9.8..10.2).contains(&tr.endpos.x), "endpos {:?}", tr.endpos);
    assert_eq!(tr.plane.normal, v(1.0, 0.0, 0.0));
    approx(tr.plane.dist, 10.0, 0.2);
}

#[test]
fn recursive_hit_from_minus_y_and_z() {
    let hull = hull_for_box(v(-10.0, -10.0, -10.0), v(10.0, 10.0, 10.0));
    let mut tr = trace_preset(v(0.0, 20.0, 0.0));
    assert!(!recursive_hull_check(&hull, 0, 0.0, 1.0, v(0.0, -20.0, 0.0), v(0.0, 20.0, 0.0), &mut tr));
    assert_eq!(tr.plane.normal, v(0.0, -1.0, 0.0));
    assert!((-10.2..-9.8).contains(&tr.endpos.y));
    approx(tr.plane.dist, 10.0, 0.2);

    let mut tr = trace_preset(v(0.0, 0.0, -20.0));
    assert!(!recursive_hull_check(&hull, 0, 0.0, 1.0, v(0.0, 0.0, 20.0), v(0.0, 0.0, -20.0), &mut tr));
    assert_eq!(tr.plane.normal, v(0.0, 0.0, 1.0));
    assert!((9.8..10.2).contains(&tr.endpos.z));
}

#[test]
fn recursive_start_inside_box() {
    let hull = hull_for_box(v(-10.0, -10.0, -10.0), v(10.0, 10.0, 10.0));
    let mut tr = trace_preset(v(20.0, 0.0, 0.0));
    let r = recursive_hull_check(&hull, 0, 0.0, 1.0, v(0.0, 0.0, 0.0), v(20.0, 0.0, 0.0), &mut tr);
    assert!(tr.startsolid);
    // старт в солиде: первый leaf SOLID ставит startsolid, дальше идёт поиск выхода
    let _ = r;
}

fn two_node_hull() -> Hull {
    // node0: x=0, children [node1, EMPTY]; node1: x=10, children [SOLID, WATER]
    // (children[0] — положительная сторона плоскости, children[1] — отрицательная)
    let planes = vec![
        MPlane { normal: v(1.0, 0.0, 0.0), dist: 0.0, typ: 0 },
        MPlane { normal: v(1.0, 0.0, 0.0), dist: 10.0, typ: 0 },
    ];
    let nodes = vec![
        ClipNode { planenum: 0, children: [1, CONTENTS_EMPTY] },
        ClipNode { planenum: 1, children: [CONTENTS_SOLID, CONTENTS_WATER] },
    ];
    Hull::new(planes, nodes, 0, 1, Vec3::ZERO, Vec3::ZERO)
}

#[test]
fn recursive_water_and_solid_leaves() {
    let hull = two_node_hull();
    // -5 -> 5: целиком в воде/пустоте слева от x=10, удара нет, inwater выставлен
    let mut tr = trace_preset(v(5.0, 0.0, 0.0));
    let r = recursive_hull_check(&hull, 0, 0.0, 1.0, v(-5.0, 0.0, 0.0), v(5.0, 0.0, 0.0), &mut tr);
    assert!(r);
    assert!(tr.inwater);
    assert_eq!(tr.fraction, 1.0);

    // 5 -> 15: удар о плоскость x=10 из воды
    let mut tr = trace_preset(v(15.0, 0.0, 0.0));
    let r = recursive_hull_check(&hull, 0, 0.0, 1.0, v(5.0, 0.0, 0.0), v(15.0, 0.0, 0.0), &mut tr);
    assert!(!r);
    approx(tr.fraction, 0.496_875, 0.01);
    approx(tr.endpos.x, 9.969, 0.05);
    assert_eq!(tr.plane.normal, v(-1.0, 0.0, 0.0));
    approx(tr.plane.dist, -10.0, 1e-6);
}

#[test]
#[should_panic(expected = "bad node number")]
fn recursive_bad_node_panics() {
    let hull = hull_for_box(v(-10.0, -10.0, -10.0), v(10.0, 10.0, 10.0));
    let mut tr = trace_preset(v(0.0, 0.0, 0.0));
    recursive_hull_check(&hull, 99, 0.0, 1.0, v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), &mut tr);
}

#[test]
fn recursive_degenerate_hull_is_inopen() {
    // first >= last (studiotrace issues в C)
    let hull = Hull::empty();
    let mut tr = trace_preset(v(1.0, 0.0, 0.0));
    assert!(recursive_hull_check(&hull, 0, 0.0, 1.0, v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), &mut tr));
    assert!(tr.inopen);
    assert!(!tr.allsolid);
}

// ---------- HullForBsp ----------

fn model_with_marks() -> BspModel {
    // hull i помечен clip_mins = (i,i,i)
    let hulls: Vec<Hull> = (0..4)
        .map(|i| {
            let mut h = hull_for_box(v(-10.0, -10.0, -10.0), v(10.0, 10.0, 10.0));
            let f = i as f32;
            h.clip_mins = v(f, f, f);
            h
        })
        .collect();
    BspModel { hulls, flags: 0 }
}

fn pm_slots(usehull: i32) -> PlayerMove {
    let mut pm = PlayerMove { usehull, ..Default::default() };
    for i in 0..4 {
        let f = i as f32;
        pm.player_mins[i] = v(f, f, f);
    }
    pm
}

#[test]
fn hull_for_bsp_selection_and_offset() {
    let mut pe = PhysEnt { origin: v(100.0, 0.0, 0.0), solid: SOLID_BSP, ..Default::default() };
    pe.model = Some(model_with_marks());
    // usehull: 1->3, 2->0, 3->2, прочее->1
    for (usehull, expect_idx) in [(1, 3usize), (2, 0), (3, 2), (0, 1)] {
        let pm = pm_slots(usehull);
        let (hull, offset) = hull_for_bsp(&pe, &pm);
        let f = expect_idx as f32;
        assert_eq!(hull.clip_mins, v(f, f, f), "usehull {usehull}");
        // offset = clip_mins - player_mins[usehull] + origin; слоты равны индексу,
        // поэтому (idx-usehull) по каждой оси + 100 по x
        assert_eq!(offset.x, f - usehull as f32 + 100.0);
        assert_eq!(offset.y, f - usehull as f32);
    }

    // liquid override: MODEL_LIQUID и solid != TRIGGER -> hulls[0]
    pe.model.as_mut().unwrap().flags = MODEL_LIQUID;
    let pm = pm_slots(1);
    let (hull, _) = hull_for_bsp(&pe, &pm);
    assert_eq!(hull.clip_mins, v(0.0, 0.0, 0.0));

    // liquid + TRIGGER -> override нет
    pe.solid = SOLID_TRIGGER;
    let (hull, _) = hull_for_bsp(&pe, &pm);
    assert_eq!(hull.clip_mins, v(3.0, 3.0, 3.0));
}

// ---------- matrices ----------

#[test]
fn check_angles_cases() {
    for a in [90.0f32, 180.0, 270.0, -90.0, -180.0, -270.0, 90.9, -270.5] {
        assert!(check_angles(a), "{a}");
    }
    for a in [0.0f32, 89.9, 91.0, 360.0, -45.0] {
        assert!(!check_angles(a), "{a}");
    }
}

#[test]
fn matrix_create_and_itransform() {
    // yaw 90: inverse-трансформ (10,0,0) -> (0,-10,0)
    let m = mat4_create_from_entity(v(0.0, 90.0, 0.0), v(10.0, 20.0, 30.0), 1.0);
    let p = mat4_vector_itransform(&m, v(20.0, 20.0, 30.0));
    approx(p.x, 0.0, 1e-4);
    approx(p.y, -10.0, 1e-4);
    approx(p.z, 0.0, 1e-4);

    // pitch 90 (vetka pitch): inverse-трансформ (1,0,0) -> (0,0,1)
    let m = mat4_create_from_entity(v(90.0, 0.0, 0.0), Vec3::ZERO, 1.0);
    let p = mat4_vector_itransform(&m, v(1.0, 0.0, 0.0));
    approx(p.x, 0.0, 1e-4);
    approx(p.y, 0.0, 1e-4);
    approx(p.z, 1.0, 1e-4);

    // roll ветка: (pitch=0,yaw=90,roll=90) строит матрицу без паники, origin в колонке 3
    let m = mat4_create_from_entity(v(0.0, 90.0, 90.0), v(1.0, 2.0, 3.0), 1.0);
    assert_eq!((m.0[0][3], m.0[1][3], m.0[2][3]), (1.0, 2.0, 3.0));

    // нулевые углы + scale 2: (7,0,0) при origin (5,0,0) -> (4,0,0)
    let m = mat4_create_from_entity(Vec3::ZERO, v(5.0, 0.0, 0.0), 2.0);
    assert_eq!(mat4_vector_itransform(&m, v(7.0, 0.0, 0.0)), v(4.0, 0.0, 0.0));
}

#[test]
fn matrix_plane_and_aabb() {
    let m = mat4_create_from_entity(Vec3::ZERO, v(10.0, 0.0, 0.0), 1.0);
    let (n, d) = mat4_transform_positive_plane(&m, v(1.0, 0.0, 0.0), 5.0);
    assert_eq!(n, v(1.0, 0.0, 0.0));
    approx(d, 15.0, 1e-6);

    // yaw 90 меняет местами протяжённости x/y
    let m = mat4_create_from_entity(v(0.0, 90.0, 0.0), Vec3::ZERO, 1.0);
    let (mins, maxs) = world_transform_aabb(&m, v(-20.0, -5.0, -5.0), v(20.0, 5.0, 5.0));
    approx(mins.x, -5.0, 1e-3);
    approx(mins.y, -20.0, 1e-3);
    approx(mins.z, -5.0, 1e-3);
    approx(maxs.x, 5.0, 1e-3);
    approx(maxs.y, 20.0, 1e-3);
    approx(maxs.z, 5.0, 1e-3);
}

// ---------- PlayerTraceExt: box / bsp ----------

#[test]
fn player_trace_box_ent_hit_and_miss() {
    let world = FakeWorld::default();
    let pm = pm_point();
    let ents = [box_ent(v(-10.0, -10.0, -10.0), v(10.0, 10.0, 10.0), Vec3::ZERO)];

    let tr = player_trace_ext(&world, &pm, v(-20.0, 0.0, 0.0), v(20.0, 0.0, 0.0), 0, &ents, -1, None);
    assert_eq!(tr.ent, 0);
    assert!((0.24..0.26).contains(&tr.fraction), "{}", tr.fraction);
    assert!((-10.2..-9.8).contains(&tr.endpos.x), "{:?}", tr.endpos);
    assert_eq!(tr.plane.normal, v(-1.0, 0.0, 0.0));
    // не-rotated: plane.dist пересчитан как dot(endpos, normal)
    approx(tr.plane.dist, -tr.endpos.x, 1e-4);

    let tr = player_trace_ext(&world, &pm, v(-20.0, 30.0, 0.0), v(20.0, 30.0, 0.0), 0, &ents, -1, None);
    assert_eq!(tr.ent, -1);
    assert_eq!(tr.fraction, 1.0);
    assert_eq!(tr.endpos, v(20.0, 30.0, 0.0));
}

#[test]
fn player_trace_expanded_by_player_hull() {
    // hull игрока ±16: box-сущность расширяется на player_maxs/mins.
    // mins' = ent.mins - player_maxs = (-10-16) -y/-z аналогично, maxs' = ent.maxs - player_mins.
    let world = FakeWorld::default();
    let pm = pm_hull0();
    let ents = [box_ent(v(-10.0, -10.0, -10.0), v(10.0, 10.0, 10.0), Vec3::ZERO)];
    // расширенный бокс по x: [-26, 26]; старт -40 -> грань -26 на доле 14/80 = 0.175
    let tr = player_trace_ext(&world, &pm, v(-40.0, 0.0, 0.0), v(40.0, 0.0, 0.0), 0, &ents, -1, None);
    assert_eq!(tr.ent, 0);
    assert!((0.16..0.19).contains(&tr.fraction), "{}", tr.fraction);
    assert!((-26.3..-25.7).contains(&tr.endpos.x), "{:?}", tr.endpos);
}

#[test]
fn player_trace_bsp_ent_with_origin() {
    let world = FakeWorld::default();
    let pm = pm_point(); // usehull 2 -> hulls[0], player_mins=0, offset=origin
    let ents = [bsp_ent(v(-10.0, -10.0, -10.0), v(10.0, 10.0, 10.0), v(100.0, 0.0, 0.0), 0, SOLID_BSP)];
    let tr = player_trace_ext(&world, &pm, v(80.0, 0.0, 0.0), v(120.0, 0.0, 0.0), 0, &ents, -1, None);
    assert_eq!(tr.ent, 0);
    assert!((0.24..0.26).contains(&tr.fraction), "{}", tr.fraction);
    assert!((89.8..90.2).contains(&tr.endpos.x), "{:?}", tr.endpos);
    assert_eq!(tr.plane.normal, v(-1.0, 0.0, 0.0));
    approx(tr.plane.dist, -tr.endpos.x, 1e-3);
}

// ---------- PlayerTraceExt: flags / filters ----------

#[test]
fn player_trace_flags() {
    let world = FakeWorld::default();
    let pm = pm_point();
    let hit = box_ent(v(-10.0, -10.0, -10.0), v(10.0, 10.0, 10.0), Vec3::ZERO);
    let start = v(-20.0, 0.0, 0.0);
    let end = v(20.0, 0.0, 0.0);

    // PM_WORLD_ONLY: обрабатывается только ents[0]; тут ents[0] далеко, ents[1] бьёт
    let far = box_ent(v(100.0, -10.0, -10.0), v(110.0, 10.0, 10.0), Vec3::ZERO);
    let ents = [far, hit.clone()];
    let tr = player_trace_ext(&world, &pm, start, end, PM_WORLD_ONLY, &ents, -1, None);
    assert_eq!(tr.ent, -1);
    assert_eq!(tr.fraction, 1.0);
    // без флага та же сцена бьёт вторую сущность
    let tr = player_trace_ext(&world, &pm, start, end, 0, &ents, -1, None);
    assert_eq!(tr.ent, 1);

    // ignore_pe
    let ents = [hit.clone()];
    let tr = player_trace_ext(&world, &pm, start, end, 0, &ents, 0, None);
    assert_eq!(tr.ent, -1);
    // фильтр задан -> ignore_pe не применяется (C else-if): фильтр=false -> удар есть
    let tr = player_trace_ext(&world, &pm, start, end, 0, &ents, 0, Some(&|_pe: &PhysEnt| false));
    assert_eq!(tr.ent, 0);
    // фильтр=true -> пропуск
    let tr = player_trace_ext(&world, &pm, start, end, 0, &ents, -1, Some(&|_pe: &PhysEnt| true));
    assert_eq!(tr.ent, -1);

    // PM_GLASS_IGNORE: rendermode != kRenderNormal пропускается
    let mut glass = hit.clone();
    glass.rendermode = 3; // kRenderGlow
    let ents = [glass];
    let tr = player_trace_ext(&world, &pm, start, end, PM_GLASS_IGNORE, &ents, -1, None);
    assert_eq!(tr.ent, -1);
    let tr = player_trace_ext(&world, &pm, start, end, 0, &ents, -1, None);
    assert_eq!(tr.ent, 0);

    // SOLID_NOT с skin != CONTENTS_NONE и моделью -> пропуск
    let mut notent = bsp_ent(v(-10.0, -10.0, -10.0), v(10.0, 10.0, 10.0), Vec3::ZERO, 0, SOLID_NOT);
    notent.skin = CONTENTS_WATER;
    let ents = [notent];
    let tr = player_trace_ext(&world, &pm, start, end, 0, &ents, -1, None);
    assert_eq!(tr.ent, -1);
}

#[test]
fn player_trace_custom_ignore_and_callback() {
    let spec = CustomSpec { fraction: 0.5, allsolid: Some(false), normal: v(0.0, 1.0, 0.0), dist: 3.0 };
    let world = FakeWorld { custom: Some(spec), ..Default::default() };
    let pm = pm_point();
    let mut pe = PhysEnt { solid: SOLID_CUSTOM, ..Default::default() };
    pe.origin = Vec3::ZERO;
    let ents = [pe.clone()];
    let start = v(-20.0, 0.0, 0.0);
    let end = v(20.0, 0.0, 0.0);

    let tr = player_trace_ext(&world, &pm, start, end, 0, &ents, -1, None);
    assert_eq!(tr.ent, 0);
    approx(tr.fraction, 0.5, 1e-6);
    // endpos пересчитан lerp'ом от start (не startsolid), plane.dist = dot(endpos, normal)
    assert_eq!(tr.endpos, v(0.0, 0.0, 0.0));
    approx(tr.plane.dist, 0.0, 1e-6);

    let tr = player_trace_ext(&world, &pm, start, end, PM_CUSTOM_IGNORE, &ents, -1, None);
    assert_eq!(tr.ent, -1);
    assert_eq!(tr.fraction, 1.0);

    // PM_STUDIO_IGNORE пропускает студийную сущность до колбэка мира
    let mut pe2 = pe.clone();
    pe2.solid = SOLID_BBOX;
    pe2.studiomodel = Some(StudioModel { model_type: MOD_STUDIO, flags: STUDIO_TRACE_HITBOX });
    let ents = [pe2];
    let tr = player_trace_ext(&world, &pm, start, end, PM_STUDIO_IGNORE, &ents, -1, None);
    assert_eq!(tr.ent, -1);
    assert_eq!(world.studio_calls.get(), 0);
}

// ---------- studio hitboxes ----------

fn studio_ent() -> PhysEnt {
    PhysEnt {
        solid: SOLID_BBOX,
        studiomodel: Some(StudioModel { model_type: MOD_STUDIO, flags: STUDIO_TRACE_HITBOX }),
        mins: v(-10.0, -10.0, -10.0),
        maxs: v(10.0, 10.0, 10.0),
        ..Default::default()
    }
}

#[test]
fn player_trace_studio_picks_nearest_hitbox() {
    let far = hull_for_box(v(30.0, -10.0, -10.0), v(40.0, 10.0, 10.0));
    let near = hull_for_box(v(-10.0, -10.0, -10.0), v(10.0, 10.0, 10.0));
    let world = FakeWorld { studio: vec![far, near], hitgroups: vec![7, 9], ..Default::default() };
    let pm = pm_hull0();
    let ents = [studio_ent()];

    let tr = player_trace_ext(&world, &pm, v(-20.0, 0.0, 0.0), v(50.0, 0.0, 0.0), 0, &ents, -1, None);
    assert_eq!(tr.ent, 0);
    assert_eq!(world.studio_calls.get(), 1);
    // size = (maxs-mins)*0.5 слота 0
    assert_eq!(*world.studio_size.borrow(), Some(v(16.0, 16.0, 36.0)));
    // ближайший — near (индекс 1): грань -10 на отрезке -20..50 ~ 0.143
    assert!((0.13..0.16).contains(&tr.fraction), "{}", tr.fraction);
    assert_eq!(tr.hitgroup, 9);
    assert_eq!(tr.plane.normal, v(-1.0, 0.0, 0.0));
}

#[test]
fn player_trace_studio_player_uses_box() {
    // pe->player: PM_HullForStudio возвращает PM_HullForBox(pe.mins, pe.maxs),
    // мир не вызывается
    let world = FakeWorld { studio: vec![hull_for_box(v(100.0, 0.0, 0.0), v(110.0, 10.0, 10.0))], hitgroups: vec![1], ..Default::default() };
    let pm = pm_hull0();
    let mut pe = studio_ent();
    pe.player = 1;
    let ents = [pe];
    let tr = player_trace_ext(&world, &pm, v(-20.0, 0.0, 0.0), v(20.0, 0.0, 0.0), 0, &ents, -1, None);
    assert_eq!(world.studio_calls.get(), 0);
    assert_eq!(tr.ent, 0);
    assert!((-10.2..-9.8).contains(&tr.endpos.x), "{:?}", tr.endpos);
}

#[test]
fn player_trace_studio_empty_hulls() {
    // hullcount < 1: allsolid=false, fraction=1, ent не обновляется
    let world = FakeWorld::default();
    let pm = pm_point();
    let ents = [studio_ent()];
    let tr = player_trace_ext(&world, &pm, v(-20.0, 0.0, 0.0), v(20.0, 0.0, 0.0), 0, &ents, -1, None);
    assert_eq!(tr.ent, -1);
    assert_eq!(tr.fraction, 1.0);
    assert!(!tr.allsolid);
}

// ---------- rotated BSP ----------

#[test]
fn player_trace_rotated_bsp_yaw90() {
    let world = FakeWorld::default();
    let pm = pm_point();
    // локальный бокс вытянут по x; сущность довернута yaw=90, origin=0
    let mut pe = bsp_ent(v(-20.0, -5.0, -5.0), v(20.0, 5.0, 5.0), Vec3::ZERO, 0, SOLID_BSP);
    pe.angles = v(0.0, 90.0, 0.0);
    let ents = [pe];
    // идём вдоль +y: в мире бокс вытянут по y (-20..20), грань y=-20 на доле ~1/6
    let tr = player_trace_ext(&world, &pm, v(0.0, -30.0, 0.0), v(0.0, 30.0, 0.0), 0, &ents, -1, None);
    assert_eq!(tr.ent, 0);
    assert!((0.16..0.18).contains(&tr.fraction), "{}", tr.fraction);
    assert!((-20.3..-19.7).contains(&tr.endpos.y), "{:?}", tr.endpos);
    approx(tr.plane.normal.x, 0.0, 1e-3);
    approx(tr.plane.normal.y, -1.0, 1e-3);
    approx(tr.plane.normal.z, 0.0, 1e-3);
    approx(tr.plane.dist, 20.0, 0.5);
}

// ---------- TestPlayerPosition ----------

#[test]
fn test_position_box_ent() {
    let world = FakeWorld::default();
    let mut pm = pm_point();
    pm.origin = v(0.0, 0.0, 0.0);
    pm.physents = vec![box_ent(v(-10.0, -10.0, -10.0), v(10.0, 10.0, 10.0), Vec3::ZERO)];

    let mut ptrace = PmTrace::default();
    let idx = test_player_position(&world, &pm, v(0.0, 0.0, 0.0), Some(&mut ptrace), None);
    assert_eq!(idx, 0);
    // zero-length trace от origin (внутри бокса) -> startsolid, fraction 0
    assert!(ptrace.startsolid);
    assert_eq!(ptrace.fraction, 0.0);

    assert_eq!(test_player_position(&world, &pm, v(20.0, 0.0, 0.0), None, None), -1);

    // фильтр пропускает единственную сущность
    assert_eq!(
        test_player_position(&world, &pm, v(0.0, 0.0, 0.0), None, Some(&|_pe: &PhysEnt| true)),
        -1
    );
}

#[test]
fn test_position_second_ent_and_bsp() {
    let world = FakeWorld::default();
    let mut pm = pm_point();
    pm.physents = vec![
        box_ent(v(100.0, -10.0, -10.0), v(110.0, 10.0, 10.0), Vec3::ZERO),
        box_ent(v(-10.0, -10.0, -10.0), v(10.0, 10.0, 10.0), Vec3::ZERO),
    ];
    assert_eq!(test_player_position(&world, &pm, v(0.0, 0.0, 0.0), None, None), 1);
    assert_eq!(test_player_position(&world, &pm, v(105.0, 0.0, 0.0), None, None), 0);
    assert_eq!(test_player_position(&world, &pm, v(50.0, 0.0, 0.0), None, None), -1);

    // BSP: точка в мировых координатах, offset учтён через HullForBsp
    let mut pm2 = pm_point();
    pm2.physents = vec![bsp_ent(v(-10.0, -10.0, -10.0), v(10.0, 10.0, 10.0), v(100.0, 0.0, 0.0), 0, SOLID_BSP)];
    assert_eq!(test_player_position(&world, &pm2, v(100.0, 0.0, 0.0), None, None), 0);
    assert_eq!(test_player_position(&world, &pm2, v(80.0, 0.0, 0.0), None, None), -1);
}

#[test]
fn test_position_custom() {
    let pmake = |custom: Option<CustomSpec>| {
        let mut pm = pm_point();
        pm.physents = vec![PhysEnt { solid: SOLID_CUSTOM, ..Default::default() }];
        let world = FakeWorld { custom, ..Default::default() };
        (pm, world)
    };
    // fake custom молчит -> trace.allsolid остаётся true (пресет в C и здесь) -> внутри
    let (pm, world) = pmake(None);
    assert_eq!(test_player_position(&world, &pm, v(0.0, 0.0, 0.0), None, None), 0);
    // fake custom сбрасывает allsolid -> не внутри
    let (pm, world) = pmake(Some(CustomSpec { fraction: 0.5, allsolid: Some(false), normal: Vec3::ZERO, dist: 0.0 }));
    assert_eq!(test_player_position(&world, &pm, v(0.0, 0.0, 0.0), None, None), -1);
}

#[test]
fn test_position_studio_hitboxes() {
    // usehull=2 обязателен для hitbox-ветки TestPlayerPosition (usehull != 2 -> бокс)
    let near = hull_for_box(v(-10.0, -10.0, -10.0), v(10.0, 10.0, 10.0));
    let world = FakeWorld { studio: vec![near], hitgroups: vec![3], ..Default::default() };
    let mut pm = pm_point();
    let mut pe = studio_ent();
    pe.mins = v(100.0, 100.0, 100.0);
    pe.maxs = v(110.0, 110.0, 110.0);
    pm.physents = vec![pe];
    // точка внутри студийного hull'а (offset=0), хотя вне pe.mins/maxs
    assert_eq!(test_player_position(&world, &pm, v(0.0, 0.0, 0.0), None, None), 0);
    assert_eq!(test_player_position(&world, &pm, v(50.0, 0.0, 0.0), None, None), -1);
}

#[test]
fn world_trait_default_hull_point_contents() {
    let world = FakeWorld::default();
    let hull = hull_for_box(v(-10.0, -10.0, -10.0), v(10.0, 10.0, 10.0));
    assert_eq!(world.hull_point_contents(Some(&hull), 0, v(0.0, 0.0, 0.0)), CONTENTS_SOLID);
    assert!(!world.transform_trace_aabb());
}
