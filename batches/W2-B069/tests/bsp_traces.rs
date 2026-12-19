//! BSP TRACES (W2-B069): живой трейс по hull0/hull1 awp_lego_2
//! через `SpawnState::bsp_trace_line/hull` + слоты enginefuncs.
//! Глаз спавна [-352,-992,92] (ступни z=64 + view 28).

use w2_b069::{BspWorldHulls, SpawnState};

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
fn bsp_traces_real_awp_lego_spawn() {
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
    let hulls = BspWorldHulls::from_brush_model(&model);
    let mut st = SpawnState::new(8, 2);
    st.set_bsp_hulls(hulls);

    let eye = [-352.0, -992.0, 92.0];
    // hull0 вниз: пол z≈0 (проверено; не 64).
    let down0 = st.bsp_trace_line(eye, [eye[0], eye[1], eye[2] - 1000.0]);
    eprintln!("live hull0 down: frac={} endpos={:?} normal={:?} contents@end={}",
        down0.fraction, down0.endpos, down0.plane_normal, st.bsp_point_contents(down0.endpos));
    assert!(down0.fraction < 1.0, "hull0 трейс вниз обязан бить пол");
    assert!(down0.endpos[2] > -5.0 && down0.endpos[2] < 10.0, "пол hull0: {:?}", down0.endpos);
    assert!(down0.plane_normal[2] > 0.5, "нормаль пола +z: {:?}", down0.plane_normal);
    // hull1 вниз: бокс игрока упирается раньше (выше) на ~36 по z.
    let down1 = st.bsp_trace_hull(eye, [eye[0], eye[1], eye[2] - 1000.0], 1);
    eprintln!("live hull1 down: frac={} endpos={:?} normal={:?}",
        down1.fraction, down1.endpos, down1.plane_normal);
    assert!(down1.fraction < 1.0);
    assert!(down1.endpos[2] > down0.endpos[2] + 5.0, "hull1 обязан бить выше hull0: {:?} vs {:?}", down1.endpos, down0.endpos);
    // Вверх — свободно.
    let up = st.bsp_trace_line(eye, [eye[0], eye[1], eye[2] + 500.0]);
    assert_eq!(up.fraction, 1.0);
    // Текстура: SV_TraceTexture по поверхностям world-модели (texinfo).
    let tex = st.bsp_trace_texture_name(down0.endpos);
    eprintln!("live trace_texture_name={tex:?}");
    assert!(!tex.is_empty(), "texinfo-имя обязано находиться на полу спавна");
}
