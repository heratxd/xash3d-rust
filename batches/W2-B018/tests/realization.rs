//! REALIZATION W2-B018: пустой impl EngineHost = только нейтральные дефолты
//! трейта; ни один вызов не паникует, чистые дефолты повторяют C-логику.
use w2_b018::*;

struct NeutralHost;
impl EngineHost for NeutralHost {}

fn close(a: vec3_t, b: vec3_t) {
    for i in 0..3 {
        assert!((a[i] - b[i]).abs() < 1e-6, "{a:?} vs {b:?}");
    }
}

#[test]
fn angle_vectors_forward_matches_mathlib() {
    let mut h = NeutralHost;
    // AngleVectors (mathlib.c): forward = [cp*cy, cp*sy, -sp]
    close(h.angle_vectors_forward([0.0, 0.0, 0.0]), [1.0, 0.0, 0.0]);
    close(h.angle_vectors_forward([0.0, 90.0, 0.0]), [0.0, 1.0, 0.0]);
    close(h.angle_vectors_forward([90.0, 0.0, 0.0]), [0.0, 0.0, -1.0]);
    close(h.angle_vectors_forward([-90.0, 180.0, 0.0]), [-0.0, 0.0, 1.0]);
}

#[test]
fn utf_and_random_defaults() {
    let mut h = NeutralHost;
    // Con_UtfProcessCharForce: ASCII как есть, ожидание продолжения = 0
    assert_eq!(h.utf_process_char(65), 65);
    assert_eq!(h.utf_process_char(0), 0);
    assert_eq!(h.utf_process_char(0xC3), 0);
    assert_eq!(h.utf_process_char(0x80), 0);
    // Com_RandomFloat без RNG-состояния: детерминированная нижняя граница
    assert_eq!(h.random_float(2.0, 5.0), 2.0);
    assert_eq!(h.random_float(5.0, 2.0), 2.0);
}

#[test]
fn net_adr_defaults_match_network_c() {
    let mut h = NeutralHost;
    let loopback = NetAdr { kind: 1, addr: [0, 0, 0, 0], port: 0 };
    let ip = NetAdr { kind: 3, addr: [127, 0, 0, 1], port: 27015 };
    // NET_CompareAdr: qboolean (1 = равны), loopback равны всегда
    assert_eq!(h.net_compare_adr(&loopback, &loopback), 1);
    assert_eq!(h.net_compare_adr(&ip, &ip), 1);
    assert_eq!(h.net_compare_adr(&ip, &NetAdr { port: 27016, ..ip }), 0);
    assert_eq!(h.net_compare_adr(&ip, &loopback), 0);
    assert_eq!(h.net_compare_adr(&NetAdr::default(), &NetAdr::default()), 0);
    // NET_AdrToString
    assert_eq!(h.net_adr_to_string(&loopback), "loopback");
    assert_eq!(h.net_adr_to_string(&ip), "127.0.0.1:27015");
    assert_eq!(h.net_adr_to_string(&NetAdr::default()), "");
    // NET_StringToAdr: localhost/loopback, dotted IP[:port], прочее = false+zero
    let mut out = NetAdr { kind: 9, addr: [9, 9, 9, 9], port: 9 };
    assert!(h.net_string_to_adr("localhost", &mut out));
    assert_eq!(out, loopback);
    assert!(h.net_string_to_adr("LOOPBACK", &mut out));
    assert_eq!(out.kind, 1);
    assert!(h.net_string_to_adr("192.168.0.2:27015", &mut out));
    assert_eq!(out, NetAdr { kind: 3, addr: [192, 168, 0, 2], port: 27015 });
    assert!(h.net_string_to_adr("10.0.0.1", &mut out));
    assert_eq!(out.port, 0);
    assert!(!h.net_string_to_adr("example.com:27015", &mut out));
    assert_eq!(out, NetAdr::default());
    assert!(!h.net_string_to_adr("999.0.0.1", &mut out));
    assert_eq!(out, NetAdr::default());
    assert!(!h.net_string_to_adr("", &mut out));
}

#[test]
fn neutral_scalar_and_trace_defaults() {
    let mut h = NeutralHost;
    assert_eq!(h.true_point_contents([0.0; 3]), CONTENTS_EMPTY);
    assert_eq!(h.event_index("anything"), 0); // CL_EventIndex: не найден = 0
    assert_eq!(h.register_sound("x.wav"), 0);
    assert_eq!(h.get_texture_parms(7), (0, 0));
    assert_eq!(h.get_sprite_parms(1, 0), (0, 0, 0));
    assert_eq!(h.box_in_pvs([0.0; 3], [1.0; 3]), 0);
    assert_eq!(h.light_for_point([0.0; 3]), [0, 0, 0]);
    assert_eq!(h.world_to_screen([1.0, 2.0, 3.0]), ([0.0; 3], 0));
    assert!(!h.fs_file_exists("x"));
    assert_eq!(h.fs_load_file("x"), None);
    assert!(!h.net_is_local_address(&NetAdr::default()));
    assert!(!h.add_visible_entity(0, 0));
    assert!(!h.dll_initialize(7));
    assert!(!h.r_init_render_api());
    assert_eq!(h.dll_get_user_entity(3), None);
    assert_eq!(h.cmdline_parm("-game"), None);
    assert_eq!(h.cursor_pos_if_mignore(true), None);
    assert_eq!(h.window_position_offset(), (0, 0));
    assert_eq!(h.get_mouse_state(), (0, 0));
    // pmove no-hit: fraction=1, endpos=end, ent=-1
    let tr = h.pm_player_trace_ext([0.0; 3], [5.0, 0.0, 0.0], 0, TraceList::PhysEnts, -1, 0, false);
    assert_eq!(tr.fraction, 1.0);
    assert_eq!(tr.endpos, [5.0, 0.0, 0.0]);
    assert_eq!(tr.ent, -1);
    assert!(!tr.allsolid && !tr.startsolid);
}

#[test]
fn clgame_smoke_on_neutral_host() {
    let mut h = NeutralHost;
    let mut g = ClGame::default();
    // CL_PointContents поверх neutral true_point_contents = CONTENTS_EMPTY
    assert_eq!(g.CL_PointContents(&mut h, [0.0; 3]), CONTENTS_EMPTY);
    // CL_InitCDAudio: файла нет, плейлист не записан, загрузка None -> false, без паники
    assert!(!g.CL_InitCDAudio(&mut h, "cdtracks.txt"));
    // CL_GetEntityByIndex: отрицательный индекс -> dll_default None
    g.entities_present = true;
    assert_eq!(g.CL_GetEntityByIndex(&mut h, -3), None);
    assert_eq!(g.CL_GetEntityByIndex(&mut h, 0), Some(0));
    // Рендер-пути на neutral-хосте не паникуют
    g.CL_DrawScreenFade(&mut h);
    g.CL_DrawHUD(&mut h, 99);
    g.CL_FreeEntity(&mut h, 0);
}
