//! LIVE HUD_PlayerMove + CL_CreateMove настоящей client DLL поверх
//! RealClientHost: handshake -> HUD_Init -> setup pmove -> шаги.

use w2_b019::RealClientHost;

fn flat_host(path: &str) -> RealClientHost {
    let root = std::env::var("CS16_DIR").expect("CS16_DIR");
    let gamedir = format!("{}/cstrike", root);
    let mut host = RealClientHost::new(&gamedir).expect("host");
    // Синтетический плоский мир: пол z=0, front(+z) EMPTY / back SOLID.
    // Hull1 — EXPANDED форма (Mod_MakeHull0): плоскость z=36 в локалке
    // халла, как в flat_floor_hulls W2-B069; offset=0 => центр садится на 36.
    let plane = w2_b074::HullPlane { normal: [0.0, 0.0, 1.0], dist: 0.0, typ: 2 };
    let plane_h1 = w2_b074::HullPlane { normal: [0.0, 0.0, 1.0], dist: 36.0, typ: 2 };
    let node = w2_b074::HullClipNode { planenum: 0, children: [-1, -2] };
    let mk = |pl: w2_b074::HullPlane, mins: [f32; 3], maxs: [f32; 3]| w2_b074::BspHullWorld::new(
        w2_b074::BspHullData {
            planes: vec![pl],
            clipnodes: vec![node],
            firstclipnode: 0,
            lastclipnode: 0,
            clip_mins: mins,
            clip_maxs: maxs,
        },
        mins,
        maxs,
        [0.0; 3],
    );
    host.client_hull0 = Some(mk(plane, [0.0; 3], [0.0; 3]));
    host.client_hull1 = Some(mk(plane_h1, [-16.0, -16.0, -36.0], [16.0, 16.0, 36.0]));
    host.cl_game
        .probe_client_dll("", path)
        .expect("probe");
    host.install_live_client_engfuncs_then_handshake()
        .expect("handshake");
    assert!(host.client_hud_init(), "HUD_Init");
    host
}

#[test]
fn client_pmove_create_move_steps_live() {
    let Ok(root) = std::env::var("CS16_DIR") else { return };
    let path = std::env::var("CLIENT_DLL_PATH")
        .unwrap_or_else(|_| format!("{}/cstrike/cl_dlls/client_org_amd64.so", root));
    if !std::path::Path::new(&path).is_file() {
        return;
    }
    let mut host = flat_host(&path);
    host.setup_client_pmove();
    {
        // Проверка офсетов зеркала против C (0x51d80=COM_LoadFile и т.д.).
        let base = host
            .cl_game
            .client_pmove
            .as_ref()
            .map(|b| b.as_ref() as *const w2_b018::PlayermoveFfi as usize)
            .unwrap_or(0);
        eprintln!(
            "[pmove] rust offsets: origin={} velocity={} frametime={} physents={} moveents={} visents={} cmd={} touchindex={} physinfo={} movevars={} pmins={} pm_info={}",
            std::mem::offset_of!(w2_b018::PlayermoveFfi, origin),
            std::mem::offset_of!(w2_b018::PlayermoveFfi, velocity),
            std::mem::offset_of!(w2_b018::PlayermoveFfi, frametime),
            std::mem::offset_of!(w2_b018::PlayermoveFfi, physents),
            std::mem::offset_of!(w2_b018::PlayermoveFfi, moveents),
            std::mem::offset_of!(w2_b018::PlayermoveFfi, visents),
            std::mem::offset_of!(w2_b018::PlayermoveFfi, cmd),
            std::mem::offset_of!(w2_b018::PlayermoveFfi, touchindex),
            std::mem::offset_of!(w2_b018::PlayermoveFfi, physinfo),
            std::mem::offset_of!(w2_b018::PlayermoveFfi, movevars),
            std::mem::offset_of!(w2_b018::PlayermoveFfi, player_mins),
            std::mem::offset_of!(w2_b018::PlayermoveFfi, pm_info_value_for_key),
        );
        for (name, off) in [
            ("COM_LoadFile", 0x51d80usize),
            ("COM_FreeFile", 0x51d88),
            ("memfgets", 0x51d90),
            ("PM_Info", 0x51ce0),
            ("RandomLong", 0x51d48),
            ("PM_PlayerTrace", 0x51d38),
        ] {
            let v = unsafe { *((base + off) as *const usize) };
            eprintln!("[pmove] {name}@{off:#x} = {v:#x}");
        }
        let _ = base;
    }
    // HUD_GetHullBounds: клиент сообщает халлы — проверяем зеркало.
    let mut mins = [0.0f32; 3];
    let mut maxs = [0.0f32; 3];
    assert!(host.cl_game.dll_get_hull_bounds(1, &mut mins, &mut maxs));
    eprintln!("[pmove] hull1 bounds mins={mins:?} maxs={maxs:?}");
    // PlayerMoveInit на зеркале.
    assert!(host.cl_game.dll_player_move_init(), "HUD_PlayerMoveInit");
    // Диагностика трейса: hull1 вниз от 100 до 0.
    {
        use w2_b074::PlayerHullWorld as _;
        let w = host.client_hull1.as_ref().unwrap();
        let tr = w.player_hull_trace([0.0, 0.0, 100.0], [0.0, 0.0, 0.0]);
        eprintln!("[pmove] trace down frac={} end={:?} allsolid={} startsolid={}", tr.fraction, tr.endpos, tr.allsolid, tr.startsolid);
        let c = w.player_hull_contents([0.0, 0.0, 50.0]);
        eprintln!("[pmove] contents at 50 = {c}");
    }
    // Старт: центр над полом z=0 на высоте 100, падаем шагами без кнопок.
    host.player_state.origin = [0.0, 0.0, 100.0];
    host.player_state.velocity = [0.0; 3];
    host.cl_game.time = 0.1;
    for i in 0..30 {
        let cmd = host
            .client_create_move_and_step(0, 0.016, [0.0, 0.0, 0.0])
            .unwrap_or_else(|e| panic!("step {i}: {e}"));
        assert!(cmd.msec > 0, "msec step {i}");
        host.cl_game.time += 0.016;
        if i < 3 {
            let pm = host.cl_game.client_pmove.as_ref().unwrap();
            eprintln!(
                "[pmove] step {i}: cmd msec={} fwd={} side={} pm.origin={:?} pm.vel={:?} pm.cmd.msec={} pm.ft={} mv.grav={} pm.gravity={} pm.friction={} pm.maxspeed={} mv.ptr={:p} state.vel={:?} state.org={:?}",
                cmd.msec, cmd.forwardmove, cmd.sidemove,
                pm.origin, pm.velocity, pm.cmd.msec, pm.frametime,
                host.cl_game.client_movevars.as_ref().map(|m| m.gravity).unwrap_or(-1.0),
                pm.gravity, pm.friction, pm.maxspeed, pm.movevars,
                host.player_state.velocity, host.player_state.origin
            );
        }
    }
    eprintln!(
        "[pmove] after 30 steps origin={:?} vel={:?} onground={} steps={}",
        host.player_state.origin,
        host.player_state.velocity,
        host.player_state.onground,
        host.client_pm_steps
    );
    assert_eq!(host.client_pm_steps, 30);
    // Клиентская физика ГУ: должен сесть на пол (центр ~36) и встать.
    assert!(
        host.player_state.origin[2] < 45.0,
        "origin z={} (ждём посадку ~36)",
        host.player_state.origin[2]
    );
}
