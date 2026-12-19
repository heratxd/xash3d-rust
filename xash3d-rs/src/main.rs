//! Rust engine entrypoint (game_launch/xash.c `main` equivalent).
//!
//! - Default: real Rust `Host_Main` via w2_b046::run_host_main_with_services
//!   (RealHostServices delegates cvar/cmd/fs/rng to sibling crates).
//!   SDL window/input is enabled only with XASH_RUST_SDL=1 (headless otherwise),
//!   so a plain run boots the engine logic without opening a window.
//! - XASH_RUST_USE_C_ENGINE=1: legacy path — dlopen C libxash.so (w3_b081).
use std::ffi::OsString;
use xash3d::w2_b046::HostServices as _;

fn env_flag(name: &str) -> bool {
    matches!(std::env::var(name).ok().as_deref(), Some("1") | Some("true") | Some("on"))
}

fn arg_value(args: &[String], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].clone())
}

fn has_arg(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn main() {
    // argv as strings (lossy for non-UTF8 args, matches C char* flow for our flags).
    let raw: Vec<OsString> = std::env::args_os().collect();
    let args: Vec<String> = raw
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let progname = args.first().cloned().unwrap_or_else(|| "xash3d".into());

    if env_flag("XASH_RUST_USE_C_ENGINE") {
        // Legacy compatibility path: real dlopen of C libxash.so.
        let code = xash3d::w3_b081::run_native_main();
        std::process::exit(code);
    }

    let dev_param = arg_value(&args, "-dev");
    let init = xash3d::w2_b046::InitCommonArgs {
        progname: progname.clone(),
        daemonize: has_arg(&args, "-daemonize"),
        noch: has_arg(&args, "-noch"),
        nodll: has_arg(&args, "-nodll"),
        console_flag: has_arg(&args, "-console"),
        dev_present: has_arg(&args, "-dev"),
        dev_param,
        dedicated_flag: has_arg(&args, "-dedicated"),
        disable_help: has_arg(&args, "-disablehelp"),
        help_flag: has_arg(&args, "-help") || has_arg(&args, "-h") || has_arg(&args, "--help"),
        rodir_arg: arg_value(&args, "-rodir"),
    };

    let has_plus_map = args.iter().any(|a| a.starts_with("+map"));
    let host_args = xash3d::w2_b046::HostMainArgs {
        init,
        b_change_game: false,
        has_change_game_handler: false,
        has_plus_map,
        build_compat: 3366,
        protocol_version: 48,
        based_version: 0.98,
        host_build: 0,
        host_ver: "rust-port/0.1".into(),
    };

    let mut svc = match std::env::var("XASH_RUST_ROOTDIR") {
        Ok(root) if !root.is_empty() => xash3d::w2_b046::RealHostServices::with_rootdir(root),
        _ => xash3d::w2_b046::RealHostServices::new(),
    };
    if env_flag("XASH_RUST_SDL") {
        svc.set_sdl_enabled(true);
        // Open a real SDL window + GL context (w3_b079 WindowGlContext via
        // RealHostServices::open_window). Size from -width/-height args.
        let w: i32 = arg_value(&args, "-width").and_then(|v| v.parse().ok()).unwrap_or(640);
        let h: i32 = arg_value(&args, "-height").and_then(|v| v.parse().ok()).unwrap_or(480);
        let fullscreen = has_arg(&args, "-fullscreen");
        match svc.open_window("Xash3D Rust", w, h, fullscreen) {
            Ok(()) => eprintln!("[rust-engine] window opened {}x{} fullscreen={}", w, h, fullscreen),
            Err(e) => eprintln!("[rust-engine] WARNING: window failed: {}", e),
        }
    }
    // Optional frame budget for headless smoke runs: XASH_RUST_FRAMES=<n>
    // (run_host_main itself takes no budget; with_frame_budget limits steps).
    if let Ok(n) = std::env::var("XASH_RUST_FRAMES") {
        if let Ok(n) = n.parse::<u64>() {
            svc.set_frame_budget(Some(n));
        }
    }
    // -game <dir>: gamefolder detection in RealHostServices picks valve/ or the
    // first liblist.gam subdir; explicit -game is queued as cbuf text like C.
    if let Some(game) = arg_value(&args, "-game") {
        svc.cbuf_add_text(&format!("game {}\n", game));
    }
    let _ = progname;

    // World load: XASH_RUST_MAP=<name> (smoke) или +map <name> на командной
    // строке (как в C: `xash3d -game cstrike +map awp_lego_2`).
    let map_arg = arg_value(&args, "+map");
    let env_map = std::env::var("XASH_RUST_MAP").ok().filter(|s| !s.is_empty());
    if let Some(map) = map_arg.or(env_map) {
        {
            // FS GAMEINFO до спавна: иначе sv-хинт gamedll пуст и живой
            // хендшейк не стартует (probe_game_dll без имени — ошибка).
            use xash3d::w2_b046::HostServices as _;
            if let Some(game) = arg_value(&args, "-game") {
                svc.set_loaded_gamefolder(game);
            }
            svc.fs_init();
            svc.fs_load_game_info();
            // SERVER SPAWN: точка спавна с сервера (W2-B070), мир — клиентом.
            let spawn = svc.server_spawn_point(&map);
            match svc.load_world_model_for_render(&map) {
                Ok(n) => {
                    eprintln!("[rust-engine] world loaded: {} ({} surfaces)", map, n);
                    if let Some((org, ang)) = spawn {
                        if let Some(cl) = svc.cl_host_mut() {
                            cl.apply_server_spawn(org, ang);
                        }
                        eprintln!("[rust-engine] server spawn: {:?} {:?}", org, ang);
                    }
                }
                Err(e) => eprintln!("[rust-engine] WARNING: world load failed: {}", e),
            }
            // LIVE CLIENT DLL: проба + Initialize(&gEngfuncs, 7) настоящей
            // client*.so (W2-B018 ClGame, зеркало серверного svspawn).
            // Только с явным рутом: <root>/<game>/cl_dlls/client{,_amd64}.so.
            if let Some(root) = std::env::var_os("XASH_RUST_ROOTDIR") {
                if let Some(game) = arg_value(&args, "-game") {
                    let gamedir = format!("{}/{}", root.to_string_lossy(), game);
                    if let Some(cl) = svc.cl_host_mut() {
                        cl.arm_client_host_ptr();
                        match cl.cl_game.probe_client_dll(&gamedir, "client") {
                            Ok(p) => match cl.install_live_client_engfuncs_then_handshake() {
                                Ok(_) => {
                                    eprintln!(
                                        "[clspawn] client handshake ok: {} exports={}/{} new={} missing={:?}",
                                        p.path,
                                        p.present.len(),
                                        xash3d::w2_b018::CDLL_EXPORTS.len(),
                                        p.present_new.len(),
                                        p.missing_critical
                                    );
                                    // Живые тела слотов + render interface + HUD_Init.
                                    if cl.client_hud_init() {
                                        eprintln!(
                                            "[clspawn] HUD_Init ok: cmds={} usermsgs={} events={} render={}",
                                            cl.client_commands.len(),
                                            cl.client_user_msgs.len(),
                                            cl.client_events.len(),
                                            cl.cl_game.client_render_api_ready
                                        );
                                    } else {
                                        eprintln!("[clspawn] HUD_Init FAILED");
                                    }
                                }
                                Err(e) => eprintln!("[clspawn] client Initialize failed: {}", e),
                            },
                            Err(e) => eprintln!("[clspawn] client probe failed: {}", e),
                        }
                    }
                }
            }
        }
    }

    // FPS: `+fps_max <n>` применяем ПОСЛЕ регистрации cvar в host_main —
    // наш cvar_get("fps_max","72") перезаписывает значение, выставленное
    // до host_main (проверено замером fps_max_now=72). Поэтому шлём через
    // cbuf ДО run_host_main: cbuf_execute внутри host_main применит его
    // после cvar_get. Дефолт фасада: 0 = безлимит как в config.cfg игры.
    let fps_arg = arg_value(&args, "+fps_max")
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(0.0);
    svc.set_fps_override(fps_arg);
    eprintln!("[rust-engine] fps_max={} (override)", fps_arg);
    let code = xash3d::w2_b046::run_host_main_with_services(host_args, &mut svc);
    // Render diagnostics (grey-frame debug): counters from the client host.
    eprintln!(
        "[rust-engine] frames_seen={} fps_max_now={} sleeptime_now={}",
        svc.frames_seen(),
        svc.cvar_value_pub("fps_max"),
        svc.cvar_value_pub("sleeptime")
    );
    let (suc, gfd, wfd, wde, werr, skip) = svc.render_diag();
    eprintln!(
        "[rust-engine] render_diag screen_updates={} gl_frames={} world_frames={} world_errors={} world_surfaces={} last_error={:?} skip_reason={:?}",
        suc,
        gfd,
        wfd,
        wde,
        svc.world_surface_count(),
        werr,
        skip
    );
    // Surface buffered console output (RealHostServices captures msg/log lines).
    print!("{}", svc.take_output());
    use std::io::Write as _;
    let _ = std::io::stdout().flush();
    std::process::exit(code);
}
