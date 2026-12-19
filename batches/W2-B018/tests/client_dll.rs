//! LIVE client DLL: таблицы экспортов (cl_game.c:52-108), раскладка
//! `cl_enginefunc_t` (cdll_int.h:116-304) и настоящий хендшейк
//! `Initialize(&gEngfuncs, 7)` на живых client*.so из CS16_DIR.

use w2_b018::*;

#[test]
fn cdll_export_tables_match_c() {
    assert_eq!(CDLL_EXPORTS.len(), 37);
    assert_eq!(CDLL_EXPORTS[0], "Initialize");
    assert_eq!(CDLL_EXPORTS[2], "HUD_Init");
    assert_eq!(CDLL_EXPORTS[29], "CL_CreateMove");
    assert_eq!(CDLL_EXPORTS[36], "KB_Find");
    assert_eq!(CDLL_NEW_EXPORTS.len(), 10);
    assert_eq!(CDLL_NEW_EXPORTS[0], "HUD_GetStudioModelInterface");
    assert_eq!(CDLL_NEW_EXPORTS[9], "IN_ClientLookEvent");
    // Без дублей внутри каждой таблицы.
    let mut sorted: Vec<_> = CDLL_EXPORTS.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), CDLL_EXPORTS.len());
}

#[test]
fn client_engfuncs_stub_table_layout() {
    assert_eq!(CL_ENGFUNC_WORDS, 134);
    assert_eq!(std::mem::size_of::<SCREENINFO>(), 532);
    let t = build_client_engfuncs_stub_table();
    assert_eq!(t.len(), 134);
    // Слот GetScreenInfo — специальный стаб, не общий.
    assert_ne!(t[CL_SLOT_GET_SCREEN_INFO], t[0]);
    // Float/double слоты — свои нулевые стабы (xmm0 валиден).
    for &i in &CL_FLOAT_SLOTS {
        assert_eq!(t[i], t[CL_FLOAT_SLOTS[0]], "float slot {i}");
        assert_ne!(t[i], t[0], "float slot {i} must differ from buf stub");
    }
    assert_ne!(t[CL_DOUBLE_SLOT], t[0]);
    // API-слоты указывают на стаб-буфер, а не на код.
    for i in CL_API_SLOTS {
        assert_ne!(t[i], 0, "api slot {i}");
        assert_ne!(t[i], t[0], "api slot {i} must be buf, not code");
    }
    // Кандидаты: голое имя -> cl_dlls/*.so + _amd64; путь -> как есть.
    assert_eq!(
        client_dll_candidates("/game/cstrike", "client"),
        vec![
            "/game/cstrike/cl_dlls/client.so".to_string(),
            "/game/cstrike/cl_dlls/client_amd64.so".to_string()
        ]
    );
    assert_eq!(
        client_dll_candidates("", "/x/y/client_org_amd64.so")[0],
        "/x/y/client_org_amd64.so"
    );
}

/// Живой хендшейк на настоящих DLL из CS16_DIR (гейт по env, как серверные
/// живые тесты W2-B070). Обе DLL (org и хак-обёртка client_amd64) должны
/// принять нейтральную таблицу и вернуть Initialize=1.
#[test]
fn client_dll_live_handshake() {
    let Ok(root) = std::env::var("CS16_DIR") else { return };
    for name in ["client_org_amd64.so", "client_amd64.so"] {
        let path = format!("{}/cstrike/cl_dlls/{}", root, name);
        if !std::path::Path::new(&path).is_file() {
            continue;
        }
        let mut g = ClGame::default();
        let probe = g
            .probe_client_dll("", &path)
            .unwrap_or_else(|e| panic!("{name} probe: {e}"));
        assert_eq!(probe.path, path);
        assert_ne!(probe.handle, 0);
        for critical in ["Initialize", "HUD_Init", "HUD_VidInit", "CL_CreateMove"] {
            assert!(
                probe.export_addrs.contains_key(critical),
                "{name} missing export {critical}"
            );
        }
        assert!(g.handshake_client_dll().expect("handshake"), "{name}");
        assert!(g.client_dll_initialized, "{name} initialized flag");
        assert_eq!(g.handshake_client_dll(), Ok(true), "{name} idempotent");
        g.unload_client_dll();
        assert!(!g.h_instance);
    }
}
