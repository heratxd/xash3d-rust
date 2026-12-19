//! BSP TRACES (W2-B064): живой point-трейс по hull0 awp_lego_2 через
//! `BspTraceHook` (W2-B074 `BspHullWorld` + W2-B054 загрузчик).
//! Спавн info_player_start "-352 -992 64"; глаз = origin + (0,0,28).
//! Трейс вниз от глаза должен бить визуальный пол hull0.

use w2_b064::{BspTraceHook, EngineHooks};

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
    v.push(std::path::PathBuf::from("/home/heratxd/cs16base/cstrike/maps/awp_lego_2.bsp"));
    v
}

#[test]
fn bsp_hook_real_awp_lego_floor() {
    let Some(path) = bsp_candidates().into_iter().find(|p| p.exists()) else {
        eprintln!("SKIP: awp_lego_2.bsp not found (set CS16_DIR/AWP_LEGO_BSP)");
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
    let mut hook = BspTraceHook::from_brush_model(&model);

    // Глаз спавна (ступни z=64 + view 28) вниз на 1000: должен упереться
    // в пол hull0 (endpos.z около плоскости пола, ent = world 0).
    let eye = [-352.0, -992.0, 92.0];
    let tr = hook.trace_move(eye, [eye[0], eye[1], eye[2] - 1000.0], 1);
    eprintln!("live hull0 trace down: ent={:?} endpos={:?} contents@end={}", tr.ent, tr.endpos, hook.point_contents(tr.endpos));
    assert_eq!(tr.ent, Some(0), "трейс вниз обязан бить world hull0");
    assert!(tr.endpos[2] > -100.0 && tr.endpos[2] < 92.0, "endpos вне пола: {:?}", tr.endpos);
    // Вверх от глаза — свободно.
    let up = hook.trace_move(eye, [eye[0], eye[1], eye[2] + 500.0], 1);
    assert_eq!(up.ent, None);
    assert_eq!(up.endpos, [eye[0], eye[1], eye[2] + 500.0]);
}
