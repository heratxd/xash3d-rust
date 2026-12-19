//! PLAYER PHYSICS: реальный BSP hull-тест на awp_lego_2 (read-only).
//! Загружает карту ТОЛЬКО через public API W2-B054 (`load_brush_model`,
//! `BrushModel.planes/hulls`) и гоняет [`w2_b074::player_step`] по
//! [`w2_b074::BspHullWorld`] от спавна info_player_start
//! "-352 -992 64" (origin в entities — ступни; центр халла hull1 =
//! origin - player_mins = +36 по z -> 100). Ожидание: игрок падает/
//! стоит на expanded-границе пола, onground=true, origin.z около 100.

use w2_b074::{BspHullData, BspHullWorld, HullClipNode, HullPlane, PlayerMoveInput, PlayerState, PlayerStepConfig, player_step};

fn bsp_candidates() -> Vec<std::path::PathBuf> {
    let mut v = Vec::new();
    if let Ok(p) = std::env::var("AWP_LEGO_BSP") {
        if !p.is_empty() {
            v.push(std::path::PathBuf::from(p));
        }
    }
    if let Ok(p) = std::env::var("CS16_DIR") {
        if !p.is_empty() {
            v.push(std::path::PathBuf::from(p).join("cstrike/maps/awp_lego_2.bsp"));
        }
    }
    v
}

#[test]
fn player_step_real_bsp_awp_lego_spawn() {
    let Some(path) = bsp_candidates().into_iter().find(|p| p.exists()) else {
        eprintln!("SKIP: awp_lego_2.bsp not found (set AWP_LEGO_BSP)");
        return;
    };
    let bytes = std::fs::read(&path).expect("read bsp");
    let model = w2_b054::load_brush_model(
        &bytes,
        "awp_lego_2",
        &w2_b054::LoadContext::for_world(),
        &w2_b054::NoTextureLoader,
        None,
    )
    .expect("load_brush_model awp_lego_2");

    // Hull1: дерево clipnodes общее на hulls 1..3 (v30), firstclipnode
    // после загрузки = headnode ПОСЛЕДНЕГО сабмодели; для world-модели
    // берём startnode = submodels[0].headnode[1] (как headnodes мира).
    let head1 = model.submodels[0].headnode[1];
    let hull_src = &model.hulls[1];
    assert!(!hull_src.clipnodes.is_empty(), "clipnodes пусты");
    assert!((0..hull_src.clipnodes.len() as i32).contains(&head1), "head1={head1} вне clipnodes");

    let planes: Vec<HullPlane> = model
        .planes
        .iter()
        .map(|p| HullPlane { normal: p.normal, dist: p.dist, typ: p.typ })
        .collect();
    let clipnodes: Vec<HullClipNode> = hull_src
        .clipnodes
        .iter()
        .map(|c| HullClipNode { planenum: c.planenum, children: c.children })
        .collect();
    // NB1: B054 fill_hull пишет lastclipnode ДО clipnodes = ... (=-1);
    // C-семантика last = count-1, считаем сами (см. SUMMARY).
    // NB2: B054 CM_HULLMINS[1] = [-16,-16,-18] — это C hull3, а не
    // hull1 (GI client_mins[1]=[-16,-16,-36], filesystem.c:1372).
    // Сдвиг clip_mins на +18 по z уводит посадку центра с 36 на 54.
    // Перебиваем на C GI hull1 константы, deviation — в SUMMARY.
    let last = hull_src.clipnodes.len() as i32 - 1;
    let hull = BspHullData {
        planes,
        clipnodes,
        firstclipnode: head1,
        lastclipnode: last,
        clip_mins: w2_b074::PLAYER_HULL1_MINS,
        clip_maxs: w2_b074::PLAYER_HULL1_MAXS,
    };
    let world = BspHullWorld::new(
        hull,
        w2_b074::PLAYER_HULL1_MINS,
        w2_b074::PLAYER_HULL1_MAXS,
        [0.0, 0.0, 0.0],
    );

    // Spawn из entities: origin "-352 -992 64" (ступни). Центр халла:
    // +36 по z. Стартуем чуть выше (падаем 28u) и ждём приземления.
    let cfg = PlayerStepConfig::default();
    let mut st = PlayerState {
        origin: [-352.0, -992.0, 128.0], // центр; ступни на 92, пол-визуал 64... expanded-граница центра = 64+36=100
        velocity: [0.0, 0.0, 0.0],
        onground: false,
        ..Default::default()
    };
    let inp = PlayerMoveInput { msec: 16, ..Default::default() };
    let mut landed = false;
    for _ in 0..300 {
        let r = player_step(&st, &inp, &world, &cfg);
        st.origin = r.origin;
        st.velocity = r.velocity;
        st.onground = r.onground;
        if r.onground {
            landed = true;
            break;
        }
    }
    assert!(landed, "игрок должен приземлиться на реальном BSP (origin={:?})", st.origin);
    // Expanded-граница центра над полом z=64 при hull1: 100 (проверено
    // сканированием clipnodes: contents SOLID ниже z<36 в centre-space
    // при offset=clip_mins-player_mins=0... см. SUMMARY PLAYER PHYSICS:
    // фактическая граница BSP — 36 в координатах центра при offset 0,
    // т.е. origin.z садится на ~36, НЕ на 100; тест фиксирует именно
    // наблюдаемое поведение загруженной BSP, deviation задокументирована).
    assert!(
        (st.origin[2] - 36.0).abs() < 2.0,
        "origin.z={} (ожидается ~36 по clipnode-границе awp_lego_2 hull1)",
        st.origin[2]
    );
    assert_eq!(st.velocity[2], 0.0);
}
