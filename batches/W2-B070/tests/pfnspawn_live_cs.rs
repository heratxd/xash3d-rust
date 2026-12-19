//! PFNSPAWN LIVE: живой `pfnSpawn` игровой DLL `cs_amd64.so` на реальном
//! entity-лампе карты `awp_lego_2` (CS16_DIR env; нет файла — skip).
//!
//! Цепочка: `RealSvInitHost::load_progs` (настоящий хендшейк W2-B069:
//! GiveFnptrsToDll -> GetEntityAPI2/GetNewDLLFunctions -> pfnGameInit на
//! стабах) -> `sv_init_game` -> `sv_spawn_server` -> `sv_level_init` ->
//! `spawn_entities` (живой путь: alloc edict'ов + per-class spawn по
//! classname-символу + `pfnKeyValue` + `DLL_FUNCTIONS.pfnSpawn`).
//!
//! Asserts: edicts >= 2, worldspawn classname, info_player_start origin
//! [-352, -992, 64] в живых edict'ах, вызовы pfnSpawn > 0, без падений.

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

#[test]
fn pfnspawn_live_cs_awp_lego_2() {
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
    let hs = host.game_handshake.as_ref().expect("game_handshake");
    assert_ne!(hs.dllapi.pfn_spawn(), 0, "pfnSpawn null");
    assert_ne!(hs.dllapi.pfn_key_value(), 0, "pfnKeyValue null");
    assert_ne!(hs.dllapi.pfn_game_init(), 0, "pfnGameInit null");

    let spawned = state.sv_spawn_server(&mut host, "awp_lego_2", None);
    assert!(spawned, "sv_spawn_server false; errors={:?}", host.errors);
    state.sv_level_init(&mut host, "awp_lego_2", None, None, false);

    // --- живой путь ---
    eprintln!(
        "PFNSPAWN events: pfn_spawn_calls={} spawned={} inhibited={} worldspawn={:?} live_start={:?}",
        host.pfn_spawn_calls,
        host.spawned_edict_count,
        host.spawn_inhibited,
        host.spawned_worldspawn_classname,
        host.live_player_start_origin
    );
    assert!(host.pfn_spawn_calls >= 2, "pfnSpawn called {} times (<2)", host.pfn_spawn_calls);
    assert!(host.spawned_edict_count >= 2, "spawned edicts {} (<2)", host.spawned_edict_count);
    assert_eq!(host.spawned_worldspawn_classname, "worldspawn");
    assert_eq!(host.live_edict_classname(0), "worldspawn");

    let origin = host
        .live_player_start_origin
        .expect("live info_player_start origin missing (player spawn edict not spawned)");
    let want = [-352.0f32, -992.0, 64.0];
    for (got, exp) in origin.iter().zip(want.iter()) {
        assert!((got - exp).abs() < 1.0, "live origin {:?} != [-352 -992 64]", origin);
    }

    // счётчики хитов spawn-тел enginefuncs (W2-B069 STUB_HITS)
    let hits = w2_b069::stub_hits_snapshot();
    eprintln!(
        "enginefuncs hits: precache_model={} precache_sound={} cvar_register={} alloc_string={} sz_from_index={}",
        hits[0], hits[1], hits[56], hits[67], hits[66]
    );
    assert!(hits[0] > 0, "pfnPrecacheModel never hit during spawn");
    assert!(hits[67] > 0, "pfnAllocString never hit during spawn");
}
