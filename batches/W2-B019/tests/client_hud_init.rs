//! LIVE HUD_Init настоящей client DLL поверх RealClientHost:
//! проба+Initialize (W2-B018), живые тела слотов + render interface
//! (W2-B019), вызов HUD_Init. Гейт по CS16_DIR.

use w2_b019::RealClientHost;

#[test]
fn client_dll_hud_init_live() {
    let Ok(root) = std::env::var("CS16_DIR") else { return };
    let gamedir = format!("{}/cstrike", root);
    if !std::path::Path::new(&format!("{}/cl_dlls/client_org_amd64.so", gamedir)).is_file() {
        return;
    }
    let mut host = RealClientHost::new(&gamedir).expect("host");
    let probe_name = std::env::var("CLIENT_DLL_PATH")
        .unwrap_or_else(|_| format!("{}/cl_dlls/client_org_amd64.so", gamedir));
    let probe = host.cl_game.probe_client_dll("", &probe_name).expect("probe");
    assert!(probe.export_addrs.contains_key("HUD_Init"));
    host.install_live_client_engfuncs_then_handshake().expect("handshake");
    assert!(host.client_hud_init(), "HUD_Init должен пройти на живых телах");
    // HUD_Init регистрирует команды/хуки/ивентs через наши слоты.
    assert!(!host.client_commands.is_empty(), "client_commands: {:?}", host.client_commands.len());
    assert!(!host.client_user_msgs.is_empty(), "user msgs hooked: {}", host.client_user_msgs.len());
    assert!(!host.client_events.is_empty(), "events hooked: {}", host.client_events.len());
    assert!(
        host.cl_game.client_render_api_ready,
        "render interface получен до HUD_Init"
    );
}

#[test]
fn client_slot69_direct() {
    let Ok(root) = std::env::var("CS16_DIR") else { return };
    let gamedir = format!("{}/cstrike", root);
    let path = "/home/heratxd/Games/cs16/cstrike/cl_dlls/client_org_amd64.so";
    if !std::path::Path::new(path).is_file() { return; }
    let mut host = RealClientHost::new(&gamedir).expect("host");
    host.cl_game.probe_client_dll("", path).expect("probe");
    assert!(host.cl_game.handshake_client_dll().expect("handshake"));
    host.install_live_client_engfuncs();
    // Слот 69 из DLL-копии: какая функция там сейчас?
    let handle = host.cl_game.client_dll_probe.as_ref().unwrap().handle;
    let base = {
        let g = w3_b081::dlsym_native(handle, "gEngfuncs");
        if g != 0 { g } else {
            let p = w3_b081::dlsym_native(handle, "g_eng");
            if p != 0 { unsafe { *(p as *const usize) } } else { 0 }
        }
    };
    eprintln!("gEngfuncs base={:#x}", base);
    assert_ne!(base, 0);
    let slot69 = unsafe { *((base + 69 * 8) as *const usize) };
    eprintln!("slot69 in dll copy = {:#x}", slot69);
    let ev: unsafe extern "C" fn(*const std::ffi::c_char, *mut std::ffi::c_void) =
        unsafe { std::mem::transmute(slot69) };
    let name = std::ffi::CString::new("EV_Test").unwrap();
    unsafe { ev(name.as_ptr(), std::ptr::null_mut()) };
    eprintln!("client_events after direct slot69: {:?}", host.client_events);
    assert_eq!(host.client_events.len(), 1);
    // Game_HookEvents внутри DLL: все слоты уже патчены — должно нахукать ~31.
    let ghe = w3_b081::dlsym_native(handle, "_Z15Game_HookEventsv");
    eprintln!("Game_HookEvents addr={:#x}", ghe);
    assert_ne!(ghe, 0);
    let f: unsafe extern "C" fn() = unsafe { std::mem::transmute(ghe) };
    unsafe { f() };
    eprintln!("client_events after Game_HookEvents: {}", host.client_events.len());
    assert!(host.client_events.len() > 1, "events via Game_HookEvents: {}", host.client_events.len());
}
