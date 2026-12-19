//! SERVER SPAWN DEBUG: реальный BSP `awp_lego_2` через цепочку
//! `sv_init_game -> sv_spawn_server -> sv_level_init -> primary_player_spawn`
//! на `w2_b070::ServerInit` + `RealSvInitHost`. Read-only: карта не
//! модифицируется, FS строится как в W2-B046 `sibling_fs` (basedir = root,
//! при наличии `loaded_gamefolder` — gamedir).
//!
//! Кандидаты пути к BSP (нет файла — тест пропускается, как в
//! W2-B074 tests/player_physics_bsp.rs):
//!   1. `AWP_LEGO_BSP` — прямой путь к файлу;
//!   2. `CS16_DIR/cstrike/maps/awp_lego_2.bsp`;
//!   3. `CS16_DIR/maps/awp_lego_2.bsp` (CS16_DIR = сам gamedir cstrike).
//! Ожидаемый спавн: `info_player_start`, origin ≈ [-352, -992, 64].

use w2_b070::{RealSvInitHost, ServerInit, SvInitHost};

/// Корень демо-установки: путь к файлу BSP, его родитель `cstrike` (gamedir)
/// и родитель gamedir (basedir/root).
fn demo_paths() -> Option<(std::path::PathBuf, std::path::PathBuf, std::path::PathBuf)> {
    let mut candidates: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(p) = std::env::var("AWP_LEGO_BSP") {
        if !p.is_empty() {
            candidates.push(std::path::PathBuf::from(p));
        }
    }
    if let Ok(p) = std::env::var("CS16_DIR") {
        if !p.is_empty() {
            let dir = std::path::PathBuf::from(p);
            candidates.push(dir.join("cstrike/maps/awp_lego_2.bsp"));
            candidates.push(dir.join("maps/awp_lego_2.bsp"));
        }
    }
    let bsp = candidates.into_iter().find(|p| p.is_file())?;
    let gamedir = bsp.parent()?.parent()?.to_path_buf(); // .../maps -> cstrike
    let root = gamedir.parent()?.to_path_buf(); // cstrike -> корень
    Some((bsp, gamedir, root))
}

/// FS строго как `W2-B046::sibling_fs` при заданном `loaded_gamefolder`:
/// `with_basedir(root)` + plain-path root + (`add_game_directory(root/<game>/)`
/// при непустом gamefolder). Пустой gamefolder = гейт FS, который чинит
/// fallback в `RealSvInitHost::load_world`.
fn sibling_fs_like(root: &std::path::Path, loaded_gamefolder: &str) -> w2_b045::Filesystem {
    let root_s = root.to_string_lossy().into_owned();
    let mut fs = w2_b045::Filesystem::with_basedir(&root_s);
    if !root_s.is_empty() {
        fs.add_plain_path(&format!("{root_s}/"), 0);
    }
    if !loaded_gamefolder.is_empty() && !root_s.is_empty() {
        fs.add_game_directory(
            &format!("{root_s}/{loaded_gamefolder}/"),
            w2_b045::FS_GAMEDIR_PATH,
        );
    }
    fs
}

/// Полная серверная цепочка спавна на реальном BSP. Возвращает точку спавна
/// хоста и признак, что `sv_spawn_server` прошёл гейт инициализации.
fn run_chain(host: &mut RealSvInitHost, state: &mut ServerInit) -> (bool, Option<w2_b070::PlayerSpawn>, bool) {
    state.sv_init_game(host);
    let spawned = state.sv_spawn_server(host, "awp_lego_2", None);
    if spawned {
        state.sv_level_init(host, "awp_lego_2", None, None, false);
    }
    (state.svs.initialized, host.primary_player_spawn(), spawned)
}

#[test]
fn server_spawn_real_bsp_awp_lego_2() {
    let Some((_bsp, gamedir, root)) = demo_paths() else {
        eprintln!("SKIP: awp_lego_2.bsp not found (set AWP_LEGO_BSP or CS16_DIR)");
        return;
    };

    // --- Сценарий A: FS как sibling_fs БЕЗ loaded_gamefolder (фасад до
    // fs_load_game_info) — гейт B046: в search path только basedir=root,
    // gamedir cstrike не зарегистрирован. load_world обязан найти карту
    // прямым fallback-чтением по кандидатам (SERVER SPAWN FIX).
    let mut host = RealSvInitHost::new(sibling_fs_like(&root, ""));
    host.allow_stub_progs = true; // DLL-хендшейк — периметр интегратора
    host.max_edicts = 900;
    let mut state = ServerInit::new();
    let (initialized, spawn, spawned) = run_chain(&mut host, &mut state);
    assert!(initialized, "svs.initialized после sv_init_game; errors={:?}", host.errors);
    assert!(spawned, "sv_spawn_server вернул false; errors={:?}", host.errors);
    let spawn = spawn.expect("primary_player_spawn None на сценарии A (FS без gamedir)");
    assert_eq!(spawn.classname, "info_player_start");
    let want = [-352.0f32, -992.0, 64.0];
    for (got, exp) in spawn.origin.iter().zip(want.iter()) {
        assert!((got - exp).abs() < 1.0, "origin {:?} != {:?}", spawn.origin, want);
    }
    assert!(!state.sv.worldmodel.as_ref().expect("worldmodel").entities.is_empty());
    assert!(state.sv.checksum != 0, "checksum горной карты обязан быть ненулевым");

    // --- Сценарий B: тот же FS, но с зарегистрированным gamedir (полный
    // sibling_fs после fs_load_game_info) — штатный путь, без fallback.
    let mut host = RealSvInitHost::new(sibling_fs_like(&root, "cstrike"));
    host.allow_stub_progs = true;
    host.max_edicts = 900;
    let mut state = ServerInit::new();
    let (initialized, spawn, spawned) = run_chain(&mut host, &mut state);
    assert!(initialized && spawned, "initialized={initialized} spawned={spawned}; errors={:?}", host.errors);
    let spawn = spawn.expect("primary_player_spawn None на сценарии B (FS с gamedir)");
    assert_eq!(spawn.classname, "info_player_start");
    for (got, exp) in spawn.origin.iter().zip([-352.0f32, -992.0, 64.0].iter()) {
        assert!((got - exp).abs() < 1.0, "origin {:?} != [-352 -992 64]", spawn.origin);
    }

    // --- Сценарий C: load_world напрямую на пути вида sibling_fs —
    // байты карты читаются и entities непусты (worldmodel.entities).
    let mut host = RealSvInitHost::new(sibling_fs_like(&root, ""));
    let loaded = host.load_world("maps/awp_lego_2.bsp", true);
    assert!(!loaded.model.entities.is_empty(), "worldmodel.entities пусты (fallback не сработал)");
    assert!(loaded.model.entities.contains("info_player_start"), "нет info_player_start в entities");
    assert!(loaded.model.numsubmodels >= 1, "numsubmodels={}", loaded.model.numsubmodels);
    assert_eq!(loaded.model.name, "maps/awp_lego_2.bsp");
    let _ = gamedir; // пути кандидатов уже проверены demo_paths
}
