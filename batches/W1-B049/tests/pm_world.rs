//! PM WORLD: адаптер BspPmoveWorld поверх w2_b074::BspHullWorld.
//! Синтетический flat-floor как в тестах W2-B074 (`bsp_hull_world_flat_floor`):
//! hull1 — одна z-плоскость dist=36 в expanded centre-space (визуальный
//! пол z=0, центр игрока встаёт на z=36), hull0 — та же плоскость
//! dist=0 в world-space (точечный халл).

use w1_b049::*;
use w2_b074::{BspHullData, BspHullWorld, HullClipNode, HullPlane, PLAYER_HULL1_MAXS};

fn flat_floor_world() -> BspPmoveWorld {
    // hull1: player_mins == clip_mins -> offset 0 (как в W2-B074 тесте)
    let hull1 = BspHullData {
        planes: vec![HullPlane {
            normal: [0.0, 0.0, 1.0],
            dist: 36.0,
            typ: 2,
        }],
        clipnodes: vec![HullClipNode {
            planenum: 0,
            children: [-1, -2],
        }],
        firstclipnode: 0,
        lastclipnode: 0,
        clip_mins: PLAYER_HULL1_MINS,
        clip_maxs: PLAYER_HULL1_MAXS,
    };
    let world1 = BspHullWorld::new(hull1, PLAYER_HULL1_MINS, PLAYER_HULL1_MAXS, [0.0; 3]);
    // hull0: точка, clip_mins/player_mins нулевые -> offset 0, пол dist=0
    let hull0 = BspHullData {
        planes: vec![HullPlane {
            normal: [0.0, 0.0, 1.0],
            dist: 0.0,
            typ: 2,
        }],
        clipnodes: vec![HullClipNode {
            planenum: 0,
            children: [-1, -2],
        }],
        firstclipnode: 0,
        lastclipnode: 0,
        clip_mins: [0.0; 3],
        clip_maxs: [0.0; 3],
    };
    let world0 = BspHullWorld::new(hull0, [0.0; 3], [0.0; 3], [0.0; 3]);
    BspPmoveWorld::new(world1).with_hull0(world0)
}

fn pm_with_world() -> PlayerMove {
    let mut pm = PlayerMove::default();
    pm.numphysent = 1; // physents[0] = мир (SV_AddLinksToPmove)
    pm.origin = [0.0, 0.0, 80.0];
    pm.usehull = 0;
    pm
}

#[test]
fn bsp_adapter_flat_floor_trace_contents_and_predicates() {
    let world = flat_floor_world();
    let pm = pm_with_world();
    let ents = &pm.physents[..1];

    // player_trace_ext вниз находит пол: центр встаёт ~36 (hull1)
    let tr = world.player_trace_ext(&pm, [0.0, 0.0, 80.0], [0.0, 0.0, -10.0], 0, ents, -1, None);
    assert!(
        tr.fraction > 0.0 && tr.fraction < 1.0,
        "fraction={}",
        tr.fraction
    );
    assert_eq!(tr.plane.normal, [0.0, 0.0, 1.0]);
    assert!(
        (tr.endpos[2] - 36.0).abs() < 1.0,
        "endpos z={} (пол 36 с DIST_EPSILON backoff)",
        tr.endpos[2]
    );
    assert_eq!(tr.ent, 0, "мир = physents[0]");
    assert!(!tr.startsolid);

    // ignore_pe == 0 пропускает мир -> no-hit как пустой trace_total в C
    let miss = world.player_trace_ext(&pm, [0.0, 0.0, 80.0], [0.0, 0.0, -10.0], 0, ents, 0, None);
    assert_eq!(miss.fraction, 1.0);
    assert_eq!(miss.ent, -1);

    // test_player_position как C (PM_TestPlayerPosition): в solid ->
    // индекс мировой physent (0), в пустом -> -1 (didn't hit anything).
    let (idx_solid, ptrace) = world.test_player_position(&pm, [0.0, 0.0, 5.0], None);
    assert_eq!(
        idx_solid, 0,
        "точка внутри пола (z=5 < 36) — мировая physent"
    );
    // квирк C: ptrace — нулевой трейс ОТ pm.origin(80), не от pos
    assert_eq!(ptrace.endpos, [0.0, 0.0, 80.0]);
    assert_eq!(ptrace.fraction, 1.0);
    let (idx_free, _) = world.test_player_position(&pm, [0.0, 0.0, 50.0], None);
    assert_eq!(idx_free, -1, "пустая точка свободна");
    // фильтр, игнорирующий мир, тоже даёт -1 даже в solid
    let ignore_world = |_pe: &PhysEnt| true;
    let (idx_filtered, _) = world.test_player_position(&pm, [0.0, 0.0, 5.0], Some(&ignore_world));
    assert_eq!(idx_filtered, -1);

    // hull_point_contents: локальные координаты (offset 0 в синтетике)
    assert_eq!(
        world.hull_point_contents(1, 0, [0.0, 0.0, 5.0]),
        CONTENTS_SOLID
    );
    assert_eq!(
        world.hull_point_contents(1, 0, [0.0, 0.0, 50.0]),
        CONTENTS_EMPTY
    );
    assert_eq!(
        world.hull_point_contents(0, 0, [0.0, 0.0, -5.0]),
        CONTENTS_SOLID
    );

    // true_point_contents по hull0 (точка, без расширения):
    // z=5 над визуальным полом 0 пуста, хотя hull1-центр z=5 — solid
    assert_eq!(world.true_point_contents([0.0, 0.0, 5.0]), CONTENTS_EMPTY);
    assert_eq!(world.true_point_contents([0.0, 0.0, -5.0]), CONTENTS_SOLID);

    // hull_for_bsp: свитч C (1->3, 2->0, 3->2, иначе 1), offset = pe.origin
    // (clip_mins == player_mins в синтетике)
    let mut pe = PhysEnt::default();
    pe.origin = [3.0, 0.0, 0.0];
    assert_eq!(world.hull_for_bsp(&pe, 0), (1, [3.0, 0.0, 0.0]));
    assert_eq!(world.hull_for_bsp(&pe, 1), (3, [3.0, 0.0, 0.0]));
    assert_eq!(world.hull_for_bsp(&pe, 2), (0, [3.0, 0.0, 0.0]));
    assert_eq!(world.hull_for_bsp(&pe, 3), (2, [3.0, 0.0, 0.0]));

    // честные дефолты, не закрываемые адаптером
    assert_eq!(world.get_model_type(1), 0);
    assert!(world
        .trace_texture(&pe, [0.0; 3], [1.0, 0.0, 0.0])
        .is_none());
    assert!(world
        .trace_surface(&pe, [0.0; 3], [1.0, 0.0, 0.0])
        .is_none());
    assert!(world.model_info(1).is_none());
}

#[test]
fn bsp_adapter_trace_line_hull0_and_svp_pfn_path() {
    struct NullHost;
    impl PmoveHost for NullHost {}

    let world = flat_floor_world();
    let pm = pm_with_world();

    // прямой trace_line: usehull=2 -> hull0, удар о визуальный пол z=0
    let tr0 = world.trace_line(
        &pm,
        [0.0, 0.0, 10.0],
        [0.0, 0.0, -10.0],
        PM_TRACELINE_PHYSENTSONLY,
        2,
        -1,
        None,
    );
    assert!(
        tr0.fraction > 0.4 && tr0.fraction < 0.6,
        "fraction={}",
        tr0.fraction
    );
    assert!(
        tr0.endpos[2].abs() < 1.0,
        "endpos z={} (hull0 пол 0)",
        tr0.endpos[2]
    );
    assert_eq!(tr0.ent, 0);

    // тот же отрезок hull1 (usehull=0): старт внутри пола -> startsolid
    let tr1 = world.trace_line(
        &pm,
        [0.0, 0.0, 10.0],
        [0.0, 0.0, -10.0],
        PM_TRACELINE_PHYSENTSONLY,
        0,
        -1,
        None,
    );
    assert!(tr1.startsolid && tr1.fraction == 0.0, "tr1={tr1:?}");

    // конец-в-конец через SvPmove::pfn_trace_line (SV_RunCmd-обёртка):
    // usehull выставляется на время вызова и восстанавливается
    let mut sv = SvPmove::new(flat_floor_world(), NullHost, 1);
    sv.pmove.numphysent = 1;
    sv.pmove.usehull = 0;
    let tr = sv.pfn_trace_line(
        [0.0, 0.0, 10.0],
        [0.0, 0.0, -10.0],
        PM_TRACELINE_PHYSENTSONLY,
        2,
        -1,
    );
    assert!(
        tr.fraction > 0.4 && tr.fraction < 0.6,
        "fraction={}",
        tr.fraction
    );
    assert!(tr.endpos[2].abs() < 1.0, "endpos z={}", tr.endpos[2]);
    assert_eq!(sv.pmove.usehull, 0, "usehull восстановлен после trace_line");
}

#[test]
fn bsp_adapter_pm_move_step_lands_on_flat_floor() {
    // шаг игрока поверх адаптера (PmHullTrace бланкет поверх player_trace_ext)
    let mut host = WorldStepHost::new(flat_floor_world());
    let mut pm = PlayerMove {
        origin: [0.0, 0.0, 80.0],
        cmd: UserCmd {
            msec: 16,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut landed = false;
    for _ in 0..200 {
        host.pm_move(&mut pm, true);
        if pm.onground >= 0 {
            landed = true;
            break;
        }
    }
    assert!(
        landed,
        "гравитация должна посадить на BSP-пол, origin={:?}",
        pm.origin
    );
    assert!(
        (pm.origin[2] - 36.0).abs() < 1.0,
        "origin z={}",
        pm.origin[2]
    );
    assert_eq!(pm.onground, 0);
    assert_eq!(pm.velocity[2], 0.0);
}
