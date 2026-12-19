//! RUN PLAYER MOVE LIVE: живой `pfnRunPlayerMove` (enginefuncs слот 104,
//! W2-B069) на РЕАЛЬНОЙ карте `awp_lego_2` и РЕАЛЬНОЙ игровой DLL
//! `cs_amd64.so` (CS16_DIR env; нет файла — skip, гейт как в
//! `pfnspawn_live_cs.rs`).
//!
//! Цепочка: `sv_init_game` (хендшейк W2-B069: GiveFnptrsToDll ->
//! GetEntityAPI2/GetNewDLLFunctions/pfnGameInit) -> `sv_spawn_server` ->
//! `sv_level_init` -> живой спавн сущностей (`pfnSpawn` по всем лампам).
//! SpawnState при этом получает `bsp_hulls` из реального BrushModel мира
//! (`BspWorldHulls::from_brush_model`, как в `spawn_live_entities` B070) —
//! `pfnRunPlayerMove` шагает фальш-клиента по hull1 этой карты.
//!
//! Шаг вызывается ЧЕРЕЗ таблицу enginefuncs хендшейка (`words[104]`,
//! C-сигнатура eiface.h:208): `void(edict, viewangles[3], fmove, smove,
//! upmove, buttons u16, impulse u8, msec u8)`, msec=16. Фаза 1 — fmove=0:
//! только гравитация fakeclient'а, стартующего на origin info_player_start
//! (центр игрока на ~28u над полом карты). Фаза 2 — ходьба fmove=320 yaw=0.
//!
//! Asserts: `run_player_move_calls` вырос ровно на число шагов, гравитация
//! применилась на реальной геометрии (z просел ровно на центр hull1-трейса
//! вниз по полу brush-мира, FL_ONGROUND), ходьба сдвинула origin по +X с
//! ненулевой скоростью, velocity записана обратно в entvars, worldspawn
//! (не-клиент) — no-op и счётчик не двигает.

use w2_b070::{RealSvInitHost, ServerInit};

fn demo_root() -> Option<std::path::PathBuf> {
    if let Ok(p) = std::env::var("CS16_DIR") {
        if !p.is_empty() {
            let dir = std::path::PathBuf::from(&p);
            if dir.join("cstrike/maps/awp_lego_2.bsp").is_file() {
                return Some(dir);
            }
            if dir.join("maps/awp_lego_2.bsp").is_file() {
                return Some(dir.parent()?.to_path_buf());
            }
        }
    }
    None
}

fn cs_dll_path(root: &std::path::Path) -> Option<std::path::PathBuf> {
    let c = root.join("cstrike/dlls/cs_amd64.so");
    if c.is_file() {
        return Some(c);
    }
    let c2 = root.join("dlls/cs_amd64.so");
    if c2.is_file() {
        return Some(c2);
    }
    None
}

type RpmFn = unsafe extern "C" fn(
    *mut std::ffi::c_void,
    *const f32,
    f32,
    f32,
    f32,
    u16,
    u8,
    u8,
);

#[test]
fn run_player_move_live_cs_awp_lego_2() {
    let Some(root) = demo_root() else {
        eprintln!("SKIP: CS16_DIR/awp_lego_2.bsp not found");
        return;
    };
    let Some(dll) = cs_dll_path(&root) else {
        eprintln!("SKIP: cs_amd64.so not found under {:?}", root);
        return;
    };
    let root_s = root.to_string_lossy().into_owned();
    let mut fs = w2_b045::Filesystem::with_basedir(&root_s);
    fs.add_plain_path(&format!("{root_s}/"), 0);
    fs.add_game_directory(
        &format!("{root_s}/cstrike/"),
        w2_b045::FS_GAMEDIR_PATH,
    );

    let mut host = RealSvInitHost::new(fs);
    host.game_dll_name = dll.to_string_lossy().into_owned();
    host.max_edicts = 900;

    let mut state = ServerInit::new();
    state.sv_init_game(&mut host);
    assert!(
        state.svs.initialized,
        "svs.initialized false after live handshake; errors={:?}",
        host.errors
    );
    assert!(host.game_dll_handshake_complete, "handshake flag not set");
    assert!(host.progs_loaded, "progs_loaded false");

    let spawned = state.sv_spawn_server(&mut host, "awp_lego_2", None);
    assert!(spawned, "sv_spawn_server false; errors={:?}", host.errors);
    state.sv_level_init(&mut host, "awp_lego_2", None, None, false);

    eprintln!(
        "RPM-LIVE spawn: pfn_spawn_calls={} spawned={} inhibited={} worldspawn={:?} live_start={:?}",
        host.pfn_spawn_calls,
        host.spawned_edict_count,
        host.spawn_inhibited,
        host.spawned_worldspawn_classname,
        host.live_player_start_origin
    );
    assert!(host.pfn_spawn_calls >= 2, "pfnSpawn called {} times (<2)", host.pfn_spawn_calls);
    assert!(host.spawned_edict_count >= 2, "spawned edicts {} (<2)", host.spawned_edict_count);

    // --- SpawnState.bsp_hulls из реального BrushModel мира ---
    // Живой спавн ставит hulls сам (spawn_live_entities B070); если по
    // какой-то причине не поставил — ставим здесь тем же способом.
    {
        let st = host.spawn_state.as_ref().expect("spawn_state after live spawn");
        eprintln!("RPM-LIVE bsp_hulls present before manual set: {}", st.bsp_hulls.is_some());
    }
    if host.spawn_state.as_ref().map(|st| st.bsp_hulls.is_none()).unwrap_or(false) {
        let world = host
            .loaded_world
            .as_ref()
            .expect("loaded_world missing: cannot build bsp_hulls");
        let hulls = w2_b069::BspWorldHulls::from_brush_model(world);
        host.spawn_state
            .as_mut()
            .expect("spawn_state")
            .set_bsp_hulls(hulls);
        eprintln!("RPM-LIVE bsp_hulls set manually from loaded_world");
    }
    assert!(
        host.spawn_state.as_ref().expect("spawn_state").bsp_hulls.is_some(),
        "bsp_hulls still None after live spawn + manual fallback"
    );

    // Реальная точка спавна из BSP (info_player_start, пост-spawn origin).
    let spawn_origin = host
        .live_player_start_origin
        .expect("live info_player_start origin missing");
    let want = [-352.0f32, -992.0, 64.0];
    for (got, exp) in spawn_origin.iter().zip(want.iter()) {
        assert!((got - exp).abs() < 1.0, "live origin {:?} != [-352 -992 64]", spawn_origin);
    }

    // Проба пола под точкой спавна по реальной геометрии:
    // трейс точкой (hull0) и боксом игрока (hull1) строго вниз.
    // hull1-endpos.z — ожидаемый центр стоящего игрока (пол brush-мира
    // + player_hull1 mins.z=-36); посадка обязана сойтись с ним.
    let hull_floor_center_z: f32 = {
        let st = host.spawn_state.as_ref().expect("spawn_state");
        let below = [spawn_origin[0], spawn_origin[1], spawn_origin[2] - 512.0];
        let dl = st.bsp_trace_line(spawn_origin, below);
        let dh = st.bsp_trace_hull(spawn_origin, below, 1);
        eprintln!(
            "RPM-LIVE floor probe: line frac={:.4} endpos={:?} startsolid={} normal={:?} | hull1 frac={:.4} endpos={:?} startsolid={} normal={:?}",
            dl.fraction, dl.endpos, dl.startsolid, dl.plane_normal,
            dh.fraction, dh.endpos, dh.startsolid, dh.plane_normal
        );
        assert!(!dh.startsolid && dh.plane_normal[2] > 0.9, "hull1 probe must hit a floor face");
        dh.endpos[2]
    };

    // --- (пере)установка живых тел на ТАБЛИЦЕ ХЕНДШЕЙКА ---
    // Как spawn_live_entities: host-таблица + приватная копия DLL
    // (g_engfuncs). Ставит thread-local SpawnState на ТЕКУЩИЙ пул.
    let st_ptr: *mut w2_b069::SpawnState = host
        .spawn_state
        .as_mut()
        .expect("spawn_state") as *mut w2_b069::SpawnState;
    let rpm_addr: usize = {
        let hs = host.game_handshake.as_mut().expect("game_handshake");
        let dll_copy = w3_b081::dlsym_native(hs.handle, "g_engfuncs");
        eprintln!("RPM-LIVE dll_copy g_engfuncs addr={:#x}", dll_copy);
        w2_b069::install_spawn_enginefuncs_with_dll_copy(
            &mut hs.enginefuncs,
            st_ptr,
            dll_copy,
        );
        hs.enginefuncs.words[104]
    };
    assert_ne!(rpm_addr, 0, "enginefuncs slot 104 (pfnRunPlayerMove) is null");
    let rpm: RpmFn = unsafe { std::mem::transmute(rpm_addr) };

    // --- fakeclient edict: канонический SV_AllocEdict (index>=1) ---
    // NB: скан `free != 0` по пулу бесполезен — нулевая инициализация
    // EdictFfi даёт free=0, а killme-сущности живого спавна не фрятся;
    // alloc_edict сам переиспользует free-слот за maxclients или
    // дописывает на num_entities (и зануляет v через init_edict_in_pool).
    let (fake_idx, ent_ptr, calls_before) = {
        let st = host.spawn_state.as_mut().expect("spawn_state");
        let ptr = st
            .alloc_edict()
            .expect("alloc_edict returned None for fakeclient");
        let base = st.edicts.as_ptr() as usize;
        let idx = ((ptr as usize) - base) / std::mem::size_of::<w2_b069::EdictFfi>();
        let classname = st.alloc_string("player");
        let e = unsafe { &mut *ptr };
        e.v.classname = classname;
        e.v.origin = spawn_origin;
        e.v.velocity = [0.0, 0.0, 0.0];
        e.v.basevelocity = [0.0, 0.0, 0.0];
        e.v.view_ofs = [0.0, 0.0, 28.0];
        e.v.flags = w2_b069::FL_CLIENT | w2_b069::FL_FAKECLIENT;
        e.v.gravity = 1.0;
        e.v.maxspeed = 0.0;
        (idx, ptr, st.run_player_move_calls)
    };
    assert!(fake_idx >= 1, "fakeclient index {fake_idx} < 1");
    eprintln!(
        "RPM-LIVE fakeclient: idx={} calls_before={} origin_start={:?}",
        fake_idx, calls_before, spawn_origin
    );

    // worldspawn (index 0): снепшот для no-op проверки ниже.
    let (world_ptr, world_origin_before, world_flags_before) = {
        let st = host.spawn_state.as_ref().expect("spawn_state");
        assert_eq!(st.edicts[0].free, 0, "worldspawn edict must be alive");
        (
            st.edicts.as_ptr() as *mut w2_b069::EdictFfi,
            st.edicts[0].v.origin,
            st.edicts[0].v.flags,
        )
    };
    assert_eq!(
        world_flags_before & (w2_b069::FL_CLIENT | w2_b069::FL_FAKECLIENT),
        0,
        "worldspawn unexpectedly has client flags: {:#x}",
        world_flags_before
    );
    eprintln!(
        "RPM-LIVE worldspawn: origin={:?} flags={:#x}",
        world_origin_before, world_flags_before
    );

    // --- шаги: viewangles yaw=0, fmove=0 (только гравитация), msec=16 ---
    let ang = [0.0f32, 0.0, 0.0];
    const STEPS: usize = 30;
    let mut vel_first: [f32; 3] = [0.0; 3];
    {
        let e = unsafe { &*ent_ptr };
        eprintln!("RPM-LIVE step 0: origin={:?} vel={:?} flags={:#x}", e.v.origin, e.v.velocity, e.v.flags);
    }
    for step in 1..=STEPS {
        unsafe { rpm(ent_ptr as *mut std::ffi::c_void, ang.as_ptr(), 0.0, 0.0, 0.0, 0, 0, 16) };
        let e = unsafe { &*ent_ptr };
        if step == 1 {
            vel_first = e.v.velocity;
        }
        eprintln!(
            "RPM-LIVE step {:2}: origin={:?} vel={:?} flags={:#x} view_ofs={:?}",
            step, e.v.origin, e.v.velocity, e.v.flags, e.v.view_ofs
        );
    }
    let (origin_after, vel_after, flags_after, calls_after) = {
        let e = unsafe { &*ent_ptr };
        let st = host.spawn_state.as_ref().expect("spawn_state");
        (
            e.v.origin,
            e.v.velocity,
            e.v.flags,
            st.run_player_move_calls,
        )
    };
    eprintln!(
        "RPM-LIVE result: origin_before={:?} origin_after={:?} vel_after_first_step={:?} vel_after={:?} flags_after={:#x} calls {}->{}",
        spawn_origin, origin_after, vel_first, vel_after, flags_after, calls_before, calls_after
    );

    // счётчик вырос ровно на число fakeclient-шагов
    assert_eq!(
        calls_after - calls_before,
        STEPS as u32,
        "run_player_move_calls delta {} != {STEPS}",
        calls_after - calls_before
    );
    // гравитация на реальной геометрии: центр просел вниз к полу
    assert!(
        origin_after[2] < spawn_origin[2] - 1.0,
        "origin z must decrease under gravity on real map: before {:?} after {:?}",
        spawn_origin,
        origin_after
    );
    assert_eq!(origin_after[0], spawn_origin[0], "fmove=0: x must not drift");
    assert_eq!(origin_after[1], spawn_origin[1], "fmove=0: y must not drift");
    // velocity записана обратно: на первом шаге ещё в падении (vz < 0)
    // либо в любом случае отличается от стартового нуля по итогам шагов
    assert!(
        vel_first[2] < 0.0 || vel_after != [0.0, 0.0, 0.0],
        "velocity never written back (first {:?}, after {:?})",
        vel_first,
        vel_after
    );
    eprintln!(
        "RPM-LIVE gravity ok: z {:?} -> {:?}, onground={}",
        spawn_origin[2],
        origin_after[2],
        flags_after & w2_b069::FL_ONGROUND != 0
    );
    // посадка ровно на пол реальной карты: центр == hull1-трейс вниз
    assert!(
        (origin_after[2] - hull_floor_center_z).abs() < 1.0,
        "landed center z {} != hull1 floor probe {} (floor top ~0 + hull 36)",
        origin_after[2],
        hull_floor_center_z
    );
    assert!(
        flags_after & w2_b069::FL_ONGROUND != 0,
        "FL_ONGROUND must be set after landing on real floor: {:#x}",
        flags_after
    );

    // --- фаза ходьбы: fmove=320 по yaw=0 (+X) стоя на полу карты ---
    const WALK_STEPS: usize = 10;
    let landed_origin = origin_after;
    for step in 1..=WALK_STEPS {
        unsafe { rpm(ent_ptr as *mut std::ffi::c_void, ang.as_ptr(), 320.0, 0.0, 0.0, 0, 0, 16) };
        let e = unsafe { &*ent_ptr };
        eprintln!(
            "RPM-LIVE walk {:2}: origin={:?} vel={:?} flags={:#x}",
            step, e.v.origin, e.v.velocity, e.v.flags
        );
    }
    let (origin_walk, vel_walk, calls_after_walk) = {
        let e = unsafe { &*ent_ptr };
        let st = host.spawn_state.as_ref().expect("spawn_state");
        (e.v.origin, e.v.velocity, st.run_player_move_calls)
    };
    eprintln!(
        "RPM-LIVE walk result: landed={:?} after_walk={:?} vel={:?} calls {}->{}",
        landed_origin, origin_walk, vel_walk, calls_after, calls_after_walk
    );
    assert_eq!(
        calls_after_walk - calls_after,
        WALK_STEPS as u32,
        "walk must increment run_player_move_calls by {WALK_STEPS}"
    );
    assert!(
        origin_walk[0] > landed_origin[0] + 1.0,
        "walk forward (+X) must move origin: landed {:?} walk {:?}",
        landed_origin,
        origin_walk
    );
    assert!(
        vel_walk[0] > 1.0,
        "forward velocity must be written back after walk: {:?}",
        vel_walk
    );
    assert!(
        (origin_walk[2] - hull_floor_center_z).abs() < 1.0,
        "walking must stay on the real floor: z {} vs probe {}",
        origin_walk[2],
        hull_floor_center_z
    );

    // --- не-клиент (worldspawn): честный no-op ---
    unsafe {
        rpm(
            world_ptr as *mut std::ffi::c_void,
            ang.as_ptr(),
            320.0,
            0.0,
            0.0,
            0,
            0,
            16,
        )
    };
    let (world_origin_after, calls_final) = {
        let e = unsafe { &*world_ptr };
        let st = host.spawn_state.as_ref().expect("spawn_state");
        (e.v.origin, st.run_player_move_calls)
    };
    eprintln!(
        "RPM-LIVE worldspawn after rpm: origin={:?} (before {:?}) calls={} (before world call {})",
        world_origin_after, world_origin_before, calls_final, calls_after_walk
    );
    assert_eq!(
        world_origin_after, world_origin_before,
        "non-client worldspawn must be a no-op"
    );
    assert_eq!(
        calls_final, calls_after_walk,
        "worldspawn call must not increment run_player_move_calls (fakeclient gate)"
    );
}
