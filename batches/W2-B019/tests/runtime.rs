//! RUNTIME (W2-B019): RealClientHost — cl_init smoke on a temp gamedir
//! (no display), cvar/fs/cmd roundtrips through the real host, and real
//! UDP packet delivery to a test-bound loopback socket (raw + sequenced
//! NetChan roundtrip).
use std::net::UdpSocket;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use w2_b019::*;

fn temp_gamedir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("w2b019-rt-{}-{}-{}", tag, std::process::id(), nanos));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn peer_socket() -> (UdpSocket, NetAddr) {
    let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
    sock.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let port = sock.local_addr().unwrap().port();
    (sock, NetAddr { ty: NA_IP, ip: [127, 0, 0, 1], port })
}

fn recv_until(sock: &UdpSocket) -> Vec<u8> {
    let mut buf = [0u8; 2048];
    let mut last_err = None;
    for _ in 0..50 {
        match sock.recv_from(&mut buf) {
            Ok((n, _)) => return buf[..n].to_vec(),
            Err(e) => {
                last_err = Some(e);
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
    panic!("no datagram arrived: {last_err:?}");
}

#[test]
fn real_host_cl_init_smoke_and_frame() {
    let dir = temp_gamedir("init");
    let mut host = RealClientHost::new(&dir).unwrap();
    host.set_frametime_override(Some(0.016));
    let mut cls = ClientStatic::default();
    let mut cl = Client::default();

    cl_init(&mut host, &mut cls, &mut cl);
    assert!(cls.initialized);
    assert_eq!(cls.state, ConnState::Disconnected);
    assert_eq!(cl.maxclients, 1);
    assert_eq!(cls.demonum, -1);
    // cvars: CLIENT_CVARS + @sentinels from Cvar_Init.
    assert!(host.cvars.len() >= CLIENT_CVARS.len());
    assert_eq!(host.cvar_string("cl_cmdrate"), "30");
    assert_eq!(host.cvar_int("cl_timeout"), 60);
    assert!(host.cvar_has_userinfo("name"));
    assert!(host.cvar_has_userinfo("rate"));
    assert!(!host.cvar_has_userinfo("cl_cmdrate"));
    // cmds: builtins (Cmd_Init in init_engine) + CLIENT_COMMANDS (init_local).
    assert!(host.cmds.cmd_exists("echo"));
    assert!(host.cmds.cmd_exists("connect"));
    assert!(host.cmds.cmd_exists("quit"));
    assert_eq!(host.init_engine_calls, 1);

    // One full frame pipeline over the real host (headless seams neutral).
    host_client_frame(&mut host, &mut cls, &mut cl);
    assert_eq!(cls.framecount, 1);
    assert_eq!(host.game_frame_calls, 1);
    assert_eq!(host.vid_check_calls, 1);
    assert_eq!(host.console_calls, 1);
    assert!(host.create_cmd_calls >= 1); // !sv_active -> send command path

    // cbuf -> console execution is real (echo builtin).
    host.cbuf_add_text("echo hello-runtime\n");
    host.run_console_engine();
    assert!(host.cmds.output_text().contains("hello-runtime"));

    // Shutdown flips initialized back off and runs the real teardown seam.
    cl_shutdown(&mut host, &mut cls, false);
    assert!(!cls.initialized);
    assert_eq!(host.shutdown_engine_calls, 1);
    assert_eq!(host.gl_video_config_calls, 1);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn real_host_cvar_roundtrip() {
    let dir = temp_gamedir("cvar");
    let mut host = RealClientHost::new(&dir).unwrap();
    let mut cls = ClientStatic::default();
    let mut cl = Client::default();
    cl_init(&mut host, &mut cls, &mut cl);

    host.set_cvar_float("cl_cmdrate", 45.0);
    assert_eq!(host.cvar_int("cl_cmdrate"), 45);
    assert_eq!(host.cvar_float("cl_cmdrate"), 45.0);

    assert!(host.set_cvar_string("name", "bob"));
    assert_eq!(host.cvar_string("name"), "bob");
    let ui = host.userinfo_string();
    assert!(ui.contains("\\name\\bob"), "userinfo: {ui}");
    assert!(ui.contains("\\cl_updaterate\\60"), "userinfo: {ui}");

    // USERINFO flag toggle off removes it from the info string.
    host.set_cvar_userinfo("name", false);
    assert!(!host.cvar_has_userinfo("name"));
    assert!(!host.userinfo_string().contains("\\name\\bob"));
    host.set_cvar_userinfo("name", true);
    assert!(host.cvar_has_userinfo("name"));

    // READ_ONLY lock lands in the registry flags.
    host.set_cvar_read_only("cl_cmdrate", "45", true);
    let flags = host.cvars.find("cl_cmdrate").unwrap().flags;
    assert_ne!(flags & w2_b043::CVAR_READ_ONLY, 0, "flags={flags:#x}");
    host.set_cvar_read_only("cl_cmdrate", "45", false);
    let flags = host.cvars.find("cl_cmdrate").unwrap().flags;
    assert_eq!(flags & w2_b043::CVAR_READ_ONLY, 0);

    // write_config_now: real file through w2_b045, ARCHIVE vars only.
    host.write_config_now();
    assert!(host.last_config_write_ok);
    let cfg = std::fs::read_to_string(dir.join("config.cfg")).unwrap();
    assert!(cfg.contains("cl_cmdrate"), "config.cfg: {cfg}");
    assert!(cfg.contains("45"), "config.cfg: {cfg}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn real_host_fs_roundtrip_through_gamedir() {
    let dir = temp_gamedir("fs");
    std::fs::write(dir.join("hello.txt"), b"disk-bytes").unwrap();
    let host = RealClientHost::new(&dir).unwrap();
    // file pre-existing on disk is visible through the FS search path.
    let got = host.fs_read_file("hello.txt").expect("hello.txt via FS");
    assert!(got.starts_with(b"disk-bytes"), "got={got:?}");
    assert!(host.fs_file_exists("hello.txt"));
    assert!(!host.fs_file_exists("missing.txt"));

    // Write through FS lands in the gamedir on real disk.
    assert!(host.fs_write_file("sub/out.bin", &[1, 2, 3, 4]));
    assert_eq!(std::fs::read(dir.join("sub/out.bin")).unwrap(), vec![1, 2, 3, 4]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn real_host_raw_packet_to_loopback_peer() {
    let dir = temp_gamedir("raw");
    let mut host = RealClientHost::new(&dir).unwrap();
    let (peer, peer_adr) = peer_socket();

    // cl_packet_f path: parse -> expand \n -> NET_SendPacket (raw UDP).
    let dest = format!("127.0.0.1:{}", peer_adr.port);
    cl_packet_f(&mut host, &["packet", &dest, "hi\\nthere"]);
    let got = recv_until(&peer);
    assert_eq!(&got[..4], &[0xFF, 0xFF, 0xFF, 0xFF]);
    assert_eq!(&got[4..], b"hi\nthere");
    assert_eq!(host.sent_packets, 1);
    assert_eq!(host.transport.sent, 1);

    // Out-of-band path: w2_b055 adds the -1 connectionless prefix itself.
    host.send_out_of_band(peer_adr, "getchallenge\n");
    let got = recv_until(&peer);
    assert_eq!(&got[..4], &[0xFF, 0xFF, 0xFF, 0xFF]);
    assert_eq!(&got[4..], b"getchallenge\n");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn real_host_sequenced_netchan_roundtrip_and_stringcmd() {
    let dir = temp_gamedir("chan");
    let mut host = RealClientHost::new(&dir).unwrap();
    // Peer = second RealClientHost transport socket + its own NetChan
    // (server side), so the wire format is validated by w2_b055 itself.
    let peer_sock = UdpSocket::bind("127.0.0.1:0").unwrap();
    let peer_port = peer_sock.local_addr().unwrap().port();
    let mut peer_transport = UdpTransport::with_socket(peer_sock);
    let host_adr055 = w2_b055::NetAdr::ip(127, 0, 0, 1, host.local_addr().port());
    let mut peer_chan = w2_b055::NetChan::new(w2_b055::NetSrc::Server, host_adr055, 0, 0.0);

    let peer_adr = NetAddr { ty: NA_IP, ip: [127, 0, 0, 1], port: peer_port };
    host.connect_netchan(peer_adr);
    assert!(host.has_netchan());
    host.write_stringcmd_engine("hello-runtime");
    host.write_packet_bytes();
    assert_eq!(host.write_packet_calls, 1);

    let mut accepted = None;
    for _ in 0..50 {
        if let Some(w2_b055::ProcessOutcome::Accepted(payload)) =
            peer_chan.receive_one(&mut peer_transport, 0.016)
        {
            accepted = Some(payload);
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let payload = accepted.expect("sequenced payload accepted by peer NetChan");
    assert_eq!(payload[0], CLC_STRINGCMD);
    assert!(payload
        .windows(b"hello-runtime".len())
        .any(|w| w == b"hello-runtime"), "payload={payload:?}");

    // Disconnect message: 3 sequenced transmits with "disconnect".
    host.send_disconnect_message();
    assert_eq!(host.disconnect_messages, 1);
    assert_eq!(host.stringcmd_log.last().map(|s| s.as_str()), Some("disconnect"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn real_host_address_parsing_and_connect_state() {
    let dir = temp_gamedir("addr");
    let mut host = RealClientHost::new(&dir).unwrap();
    // Numeric 127.0.0.1 is NA_IP in C semantics (only literal "loopback"
    // is NA_LOOPBACK); is_local still matches via the ip field.
    assert_eq!(
        host.parse_address("127.0.0.1:27016"),
        Some(NetAddr { ty: NA_IP, ip: [127, 0, 0, 1], port: 27016 })
    );
    assert_eq!(host.parse_address("loopback"), Some(NetAddr::loopback()));
    assert_eq!(host.parse_address("1.2.3.4"), Some(NetAddr { ty: NA_IP, ip: [1, 2, 3, 4], port: 0 }));
    assert_eq!(host.parse_address(""), None);
    assert_eq!(host.parse_address_nb("bad host!!"), (0, NetAddr::default()));

    // Full connect flow through the stateful entrypoints + own-state seams.
    host.set_frametime_override(Some(0.016));
    host.set_realtime_override(Some(100.0));
    let mut cls = ClientStatic::default();
    let mut cl = Client::default();
    cl_init(&mut host, &mut cls, &mut cl);
    let (peer, peer_adr) = peer_socket();
    let dest = format!("127.0.0.1:{}", peer_adr.port);
    cl_connect_f(&mut host, &mut cls, &mut cl, &["connect", &dest]);
    assert_eq!(cls.state, ConnState::Connecting);
    // Resend fires immediately (connect_time armed to MAX_HEARTBEAT):
    // real getchallenge datagram lands on the peer socket.
    cl_check_for_resend(&mut host, &mut cls);
    assert_eq!(cls.serveradr, peer_adr);
    let got = recv_until(&peer);
    assert_eq!(&got[..4], &[0xFF, 0xFF, 0xFF, 0xFF]);
    assert_eq!(&got[4..], b"getchallenge\n");
    assert!(host.messages.iter().any(|m| m.contains("Connecting to")));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn runtime_render_world_headless_gate_and_refdef() {
    let dir = temp_gamedir("worldgate");
    let mut host = RealClientHost::new(&dir).unwrap();
    host.own_cls.initialized = true;
    // gl_enabled=false (дефолт): update_screen не трогает ни один GL-счётчик,
    // renderer не создаётся, мир не рисуется — даже с загруженной моделью.
    host.set_world_model(Some(w3_b020::Model::default()));
    host.update_screen_engine();
    assert_eq!(host.screen_update_calls, 1);
    assert_eq!(host.gl_frames_drawn, 0);
    assert_eq!(host.world_frames_drawn, 0);
    assert_eq!(host.world_vbo_generations, 0);
    assert!(host.renderer.is_none());
    assert!(host.last_refdef.is_none());
    // refdef считается без GL: scr_fov cvar, origin+view_ofs, angles+punch.
    host.view_state = w3_b026::FrameViewState {
        origin: [10.0, 20.0, 30.0],
        angles: [0.0, 90.0, 0.0],
        view_ofs: [0.0, 0.0, 28.0],
        velocity: [0.0; 3],
        punchangle: [2.0, 0.0, 0.0],
        viewsize: 100,
    };
    host.register_cvar(&CvarSpec { name: "scr_fov", default: "200", flags: 0, description: "" });
    let rd = host.compute_frame_refdef();
    assert_eq!(rd.fov, 150.0); // bound(10, scr_fov, 150)
    assert_eq!(rd.vieworg, [10.0, 20.0, 58.0]);
    assert_eq!(rd.angles, [2.0, 90.0, 0.0]);
    assert_eq!(rd.viewport, [0, 0, 640, 432]); // viewsize=100 -> sb_lines=48
    assert_eq!(host.last_refdef, Some(rd));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn runtime_render_world_synthetic_model_prep_and_draw_recording() {
    let dir = temp_gamedir("worldsynth");
    let mut host = RealClientHost::new(&dir).unwrap();
    // Синтетическая мировая модель в типе w3_b020: один квад-поверхность.
    let mut model = w3_b020::Model::default();
    model.name = "maps/synth.bsp".to_string();
    model.textures = vec![Some(w3_b020::TextureDef::new("synth", 64, 64, 7))];
    let mut surf = w3_b020::Surface::default();
    surf.texinfo = w3_b020::TexInfoDef {
        vecs: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]],
        texture: Some(0),
        flags: 0,
    };
    model.vertexes = vec![
        [0.0, 0.0, 0.0],
        [64.0, 0.0, 0.0],
        [64.0, 64.0, 0.0],
        [0.0, 64.0, 0.0],
    ];
    model.edges = vec![
        w3_b020::EdgeDef { v: [0, 1] },
        w3_b020::EdgeDef { v: [1, 2] },
        w3_b020::EdgeDef { v: [2, 3] },
        w3_b020::EdgeDef { v: [3, 0] },
    ];
    model.surfedges = vec![1, 2, 3, 4];
    surf.firstedge = 0;
    surf.numedges = 4;
    model.surfaces = vec![surf];
    model.leafs = vec![w3_b020::BspLeaf::default()];
    model.nodes = vec![w3_b020::BspNode {
        visframe: 1,
        parent: None,
        children: [w3_b020::NodeRef::Leaf(0), w3_b020::NodeRef::Leaf(0)],
        firstsurface: 0,
        numsurfaces: 1,
        ..Default::default()
    }];
    host.set_world_model(Some(model));
    // prepare: билдер полигона + generate_vbo — чисто CPU, без контекста.
    assert!(host.prepare_world_surfaces(), "prep err: {:?}", host.world_last_error);
    assert_eq!(host.world_vbo_generations, 1);
    assert!(!host.world_model.as_ref().unwrap().surfaces[0].polys.is_empty());
    // draw_world_frame_with на RecordingGl: обход + цепочки реально ходят
    // в бэкенд (bind/begin/vertex), счётчик кадров мира растёт.
    let rd = host.compute_frame_refdef();
    let mut rec = w3_b020::RecordingGl::default();
    assert!(host.draw_world_frame_with(&mut rec, &rd, 640, 480), "draw err: {:?}", host.world_last_error);
    assert_eq!(host.world_frames_drawn, 1);
    assert_eq!(host.world_draw_errors, 0);
    assert!(!rec.calls.is_empty(), "RecordingGl получил вызовы: {:?}", rec.calls.len());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn brush_to_render_model_synthetic_conversion() {
    // Синтетический BrushModel напрямую (без BSP): 2 поверхности (вторая —
    // с висячими индексами plane/texinfo и light_sample_ofs=None).
    let brush = w2_b054::BrushModel {
        name: "maps/synth.bsp".to_string(),
        version: 30,
        world: w2_b054::WorldInfo::default(),
        submodels: vec![w2_b054::SubModel {
            mins: [0.0, 0.0, 5.0],
            maxs: [64.0, 64.0, 5.0],
            origin: [0.0; 3],
            headnode: [0; 4],
            visleafs: 1,
            firstface: 0,
            numfaces: 1,
        }],
        submodel_views: vec![w2_b054::SubModelView {
            mins: [0.0, 0.0, 5.0],
            maxs: [64.0, 64.0, 5.0],
            origin: [0.0; 3],
            headnode: [0; 4],
            firstmodelsurface: 0,
            nummodelsurfaces: 1,
            radius: 90.0,
            numleafs: 1,
            flags: 0,
        }],
        planes: vec![w2_b054::MPlane { normal: [0.0, 0.0, 1.0], dist: 5.0, typ: 2, signbits: 0 }],
        leafs: vec![
            w2_b054::MLeaf {
                contents: -2,
                visframe: 0,
                minmaxs: [0.0; 6],
                parent: None,
                compressed_vis_ofs: None,
                compressed_pas_ofs: None,
                firstmarksurface: 0,
                nummarksurfaces: 0,
                ambient_sound_level: [0; 4],
            },
            w2_b054::MLeaf {
                contents: -1,
                visframe: 0,
                minmaxs: [0.0, 0.0, 5.0, 64.0, 64.0, 5.0],
                parent: Some(0),
                compressed_vis_ofs: Some(0),
                compressed_pas_ofs: None,
                firstmarksurface: 0,
                nummarksurfaces: 1,
                ambient_sound_level: [1, 2, 3, 4],
            },
        ],
        vertexes: vec![
            w2_b054::MVertex { position: [0.0, 0.0, 5.0] },
            w2_b054::MVertex { position: [64.0, 0.0, 5.0] },
            w2_b054::MVertex { position: [64.0, 64.0, 5.0] },
            w2_b054::MVertex { position: [0.0, 64.0, 5.0] },
        ],
        edges: vec![
            w2_b054::MEdge { v: [0, 1], cached_edge_offset: 0 },
            w2_b054::MEdge { v: [1, 2], cached_edge_offset: 0 },
            w2_b054::MEdge { v: [2, 3], cached_edge_offset: 0 },
            w2_b054::MEdge { v: [3, 0], cached_edge_offset: 0 },
        ],
        nodes: vec![w2_b054::MNode {
            contents: 0,
            visframe: 0,
            minmaxs: [0.0, 0.0, 5.0, 64.0, 64.0, 5.0],
            parent: None,
            plane: 0,
            children: [w2_b054::TreeRef::Leaf(1), w2_b054::TreeRef::Leaf(0)],
            firstsurface: 0,
            numsurfaces: 1,
        }],
        texinfo: vec![w2_b054::MTexInfo {
            vecs: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]],
            mipadjust: 3.0,
            texture: 0,
            flags: 0,
        }],
        surfaces: vec![
            w2_b054::MSurface {
                visframe: 3,
                plane: 0,
                flags: w2_b054::SURF_PLANEBACK,
                firstedge: 0,
                numedges: 4,
                texturemins: [0, 0],
                extents: [64, 64],
                texinfo: 0,
                styles: [0, 255, 255, 255],
                light_sample_ofs: Some(2),
            },
            w2_b054::MSurface {
                plane: 99,   // висячий plane
                texinfo: 99, // висячий texinfo
                ..Default::default() // light_sample_ofs: None
            },
        ],
        surfedges: vec![1, 2, 3, 4],
        marksurfaces: vec![0],
        textures: vec![w2_b054::TextureInfo {
            name: "brick".to_string(),
            width: 64,
            height: 64,
            gl_texturenum: 7,
            fb_texturenum: 0,
            nm_texturenum: 0,
            anim_total: 0,
            anim_min: 0,
            anim_max: 0,
            anim_next: None,
            alternate_anims: None,
        }],
        visdata: vec![0b10],
        pas_data: Vec::new(),
        lightdata: vec![
            w2_b054::Color24 { r: 10, g: 20, b: 30 },
            w2_b054::Color24 { r: 40, g: 50, b: 60 },
            w2_b054::Color24 { r: 70, g: 80, b: 90 },
            w2_b054::Color24 { r: 1, g: 2, b: 3 },
        ],
        deluxedata: Vec::new(),
        entities: Vec::new(),
        hulls: std::array::from_fn(|_| w2_b054::Hull::default()),
        numclipnodes: 0,
        numframes: 2,
        numleafs: 1,
        mins: [0.0, 0.0, 5.0],
        maxs: [64.0, 64.0, 5.0],
        radius: 90.0,
        flags: 0,
        wadlist: Vec::new(),
        max_surfaces: 1,
    };

    let m = w2_b019::brush_to_render_model(&brush);
    assert_eq!(m.name, "maps/synth.bsp");
    assert!(m.is_brush);
    assert!(!m.is_submodel);
    assert_eq!(m.mins, brush.mins);
    assert_eq!(m.maxs, brush.maxs);
    assert_eq!(m.radius, 90.0);
    assert_eq!(m.firstmodelsurface, 0);
    assert_eq!(m.nummodelsurfaces, 1);
    assert_eq!(m.surfaces.len(), 2);
    assert_eq!(m.extras.len(), 2);
    assert_eq!(m.textures.len(), 1);
    let tex = m.textures[0].as_ref().expect("texture Some");
    assert_eq!(tex.name, "brick");
    assert_eq!((tex.width, tex.height, tex.gl_texturenum), (64, 64, 7));
    assert_eq!(m.vertexes.len(), 4);
    assert_eq!(m.edges.len(), 4);
    assert_eq!(m.surfedges, vec![1, 2, 3, 4]);
    assert_eq!(m.nodes.len(), 1);
    assert_eq!(m.nodes[0].children, [w3_b020::NodeRef::Leaf(1), w3_b020::NodeRef::Leaf(0)]);
    assert_eq!((m.nodes[0].firstsurface, m.nodes[0].numsurfaces), (0, 1));
    assert_eq!(m.leafs.len(), 2);
    assert_eq!(m.leafs[1].marksurfaces, vec![0]);
    assert_eq!(m.lightdata.len(), 4);
    assert_eq!(m.lightdata[0], w3_b020::Color24 { r: 10, g: 20, b: 30 });
    assert_eq!(m.deluxedata, None);
    assert!(m.has_lightdata);

    let s = &m.surfaces[0];
    assert_eq!(s.visframe, 3);
    assert_eq!(s.plane.normal, [0.0, 0.0, 1.0]);
    assert_eq!((s.plane.dist, s.plane.ty), (5.0, 2));
    assert_eq!(s.flags, w3_b020::SURF_PLANEBACK);
    assert_eq!((s.firstedge, s.numedges), (0, 4));
    assert_eq!(s.texturemins, [0, 0]);
    assert_eq!(s.extents, [64, 64]);
    assert_eq!(s.texinfo.vecs, [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]]);
    assert_eq!(s.texinfo.texture, Some(0));
    assert_eq!(s.styles, [0, 255, 255, 255]);
    assert_eq!(s.samples_offset, 2);
    assert!(s.polys.is_empty()); // построит ленивый prep
    assert_eq!((s.light_s, s.light_t, s.lightmaptexturenum), (0, 0, 0));

    // Висячие индексы: plane default, texinfo texture None, samples — sentinel.
    let s2 = &m.surfaces[1];
    assert_eq!(s2.plane, w3_b020::Plane::default());
    assert_eq!(s2.texinfo.texture, None);
    assert_eq!(s2.samples_offset, m.lightdata.len());
    assert!(m.surface_samples(s2).is_empty());
}

#[test]
fn load_world_model_missing_map_is_err_no_panic() {
    let dir = temp_gamedir("worldmiss");
    let mut host = RealClientHost::new(&dir).unwrap();
    let err = host.load_world_model("does_not_exist_map").unwrap_err();
    assert!(err.contains("maps/does_not_exist_map.bsp"), "err: {err}");
    assert!(!host.has_world_model());
    assert!(host.world_model.is_none());
    assert!(host.load_world_model("maps/nope.bsp").is_err());
    assert!(host.load_world_model("").is_err());
    assert!(host.load_world_model("*0").is_err());
    assert!(host.world_model.is_none());
    std::fs::remove_dir_all(&dir).ok();
}

/// Крошечный валидный HL-BSP v30 (1 треугольная грань, 1 miptex) — по образцу
/// ручного билдера из тестов w2_b054, тело здесь своё.
fn tiny_bsp() -> Vec<u8> {
    let entities: Vec<u8> = b"{ \"wad\" \"a.wad;b.wad\" \"mapversion\" \"220\" \"message\" \"hi\" }\0".to_vec();
    assert_ne!(entities.len() % 20, 0, "иначе сработает swapped-lump эвристика");
    let mut planes = Vec::new();
    for x in [1.0f32, 0.0, 0.0, 0.0] {
        planes.extend_from_slice(&x.to_le_bytes());
    }
    planes.extend_from_slice(&0i32.to_le_bytes());
    // textures: num=1, один mip "brick" 16x16
    let mut tex = Vec::new();
    tex.extend_from_slice(&1i32.to_le_bytes());
    tex.extend_from_slice(&8i32.to_le_bytes()); // dataofs[0] = 4 + 1*4
    let mut mip = Vec::new();
    let mut nm = [0u8; 16];
    nm[..5].copy_from_slice(b"brick");
    mip.extend_from_slice(&nm);
    mip.extend_from_slice(&16u32.to_le_bytes());
    mip.extend_from_slice(&16u32.to_le_bytes());
    mip.extend_from_slice(&40u32.to_le_bytes());
    for _ in 0..3 {
        mip.extend_from_slice(&0u32.to_le_bytes());
    }
    mip.extend(std::iter::repeat(0x7fu8).take(64));
    tex.extend_from_slice(&mip);
    let mut verts = Vec::new();
    for v in [[0.0f32, 0.0, 0.0], [16.0, 0.0, 0.0], [0.0, 16.0, 0.0]] {
        for x in v {
            verts.extend_from_slice(&x.to_le_bytes());
        }
    }
    let visibility: Vec<u8> = vec![0b10];
    let mut nodes = Vec::new();
    nodes.extend_from_slice(&0i32.to_le_bytes());
    nodes.extend_from_slice(&(-2i16).to_le_bytes());
    nodes.extend_from_slice(&(-1i16).to_le_bytes());
    for x in [-16i16, -16, 0] {
        nodes.extend_from_slice(&x.to_le_bytes());
    }
    for x in [16i16, 16, 16] {
        nodes.extend_from_slice(&x.to_le_bytes());
    }
    nodes.extend_from_slice(&0u16.to_le_bytes());
    nodes.extend_from_slice(&1u16.to_le_bytes());
    let mut texinfo = Vec::new();
    for v in [[1.0f32, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]] {
        for x in v {
            texinfo.extend_from_slice(&x.to_le_bytes());
        }
    }
    texinfo.extend_from_slice(&0i32.to_le_bytes());
    texinfo.extend_from_slice(&0i32.to_le_bytes());
    let mut faces = Vec::new();
    faces.extend_from_slice(&0u16.to_le_bytes());
    faces.extend_from_slice(&0i16.to_le_bytes());
    faces.extend_from_slice(&0i32.to_le_bytes());
    faces.extend_from_slice(&3i16.to_le_bytes());
    faces.extend_from_slice(&0i16.to_le_bytes());
    faces.extend_from_slice(&[0u8, 255, 255, 255]);
    faces.extend_from_slice(&0i32.to_le_bytes());
    let lighting: Vec<u8> = vec![128, 64, 32];
    let mut clip = Vec::new();
    clip.extend_from_slice(&0i32.to_le_bytes());
    clip.extend_from_slice(&(-2i16).to_le_bytes());
    clip.extend_from_slice(&(-1i16).to_le_bytes());
    let mk_leaf = |contents: i32, visofs: i32, firstmark: u16, nummark: u16, amb: [u8; 4]| {
        let mut l = Vec::new();
        l.extend_from_slice(&contents.to_le_bytes());
        l.extend_from_slice(&visofs.to_le_bytes());
        for x in [-16i16, -16, 0] {
            l.extend_from_slice(&x.to_le_bytes());
        }
        for x in [16i16, 16, 16] {
            l.extend_from_slice(&x.to_le_bytes());
        }
        l.extend_from_slice(&firstmark.to_le_bytes());
        l.extend_from_slice(&nummark.to_le_bytes());
        l.extend_from_slice(&amb);
        l
    };
    let mut leafs = Vec::new();
    leafs.extend(mk_leaf(-2, -1, 0, 0, [0; 4])); // CONTENTS_SOLID
    leafs.extend(mk_leaf(-1, 0, 0, 1, [10, 20, 30, 40])); // CONTENTS_EMPTY
    let marks: Vec<u8> = 0u16.to_le_bytes().to_vec();
    let mut edges = Vec::new();
    for e in [[0u16, 0u16], [0, 1], [1, 2], [2, 0]] {
        for x in e {
            edges.extend_from_slice(&x.to_le_bytes());
        }
    }
    let mut surfedges = Vec::new();
    for e in [1i32, 2, 3] {
        surfedges.extend_from_slice(&e.to_le_bytes());
    }
    let mut models = Vec::new();
    for v in [[-16.0f32, -16.0, 0.0], [16.0, 16.0, 0.0], [0.0, 0.0, 0.0]] {
        for x in v {
            models.extend_from_slice(&x.to_le_bytes());
        }
    }
    for _ in 0..4 {
        models.extend_from_slice(&0i32.to_le_bytes());
    }
    models.extend_from_slice(&1i32.to_le_bytes()); // visleafs
    models.extend_from_slice(&0i32.to_le_bytes()); // firstface
    models.extend_from_slice(&1i32.to_le_bytes()); // numfaces
    assert_eq!(models.len(), 64);

    let payloads: Vec<&[u8]> = vec![
        &entities, &planes, &tex, &verts, &visibility, &nodes, &texinfo, &faces, &lighting,
        &clip, &leafs, &marks, &edges, &surfedges, &models,
    ];
    let hdr_size = 4 + 15 * 8;
    let mut out = vec![0u8; hdr_size];
    out[0..4].copy_from_slice(&30i32.to_le_bytes()); // HLBSP_VERSION
    let mut ofs = hdr_size as i32;
    for (i, p) in payloads.iter().enumerate() {
        out[4 + i * 8..4 + i * 8 + 4].copy_from_slice(&ofs.to_le_bytes());
        out[4 + i * 8 + 4..4 + i * 8 + 8].copy_from_slice(&(p.len() as i32).to_le_bytes());
        ofs += p.len() as i32;
    }
    for p in &payloads {
        out.extend_from_slice(p);
    }
    out
}

#[test]
fn load_world_model_from_temp_gamedir_tiny_bsp() {
    let dir = temp_gamedir("worldbsp");
    std::fs::create_dir_all(dir.join("maps")).unwrap();
    std::fs::write(dir.join("maps/tiny.bsp"), tiny_bsp()).unwrap();
    let mut host = RealClientHost::new(&dir).unwrap();

    // Голое имя: maps/ и .bsp добавляются сами; вернулось число поверхностей.
    assert_eq!(host.load_world_model("tiny"), Ok(1));
    assert!(host.has_world_model());
    let m = host.world_model.as_ref().unwrap();
    assert_eq!(m.name, "maps/tiny.bsp");
    assert_eq!(m.surfaces.len(), 1);
    assert_eq!(m.surfaces[0].numedges, 3);
    assert_eq!(m.textures[0].as_ref().unwrap().name, "brick");
    assert!(m.has_lightdata);
    // Конвертированная модель проходит ленивый CPU-prep хоста без GL.
    assert!(host.prepare_world_surfaces(), "prep err: {:?}", host.world_last_error);
    assert!(!host.world_model.as_ref().unwrap().surfaces[0].polys.is_empty());

    // Полный путь с maps/ и .bsp не дублируется.
    host.set_world_model(None);
    assert_eq!(host.load_world_model("maps/tiny.bsp"), Ok(1));
    assert!(host.world_model.is_some());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn load_world_model_registers_gamedir_from_root_liblist_subdir() {
    // WORLD LOAD FS FIX: хост построен с САМИМ root (как ленивый cl_host
    // фасада до fs_load_game_info: gamefolder пуст, gamedir=root) —
    // конструктор регистрирует в FS только root/, карта же лежит в
    // root/cstrike/maps/. Без фикса: "cannot read 'maps/tiny.bsp' via
    // filesystem". gamedir-кандидаты НЕ предрегистрируются.
    let root = temp_gamedir("worldroot");
    let cstrike = root.join("cstrike");
    std::fs::create_dir_all(cstrike.join("maps")).unwrap();
    std::fs::write(cstrike.join("liblist.gam"), b"game \"Counter-Strike\"\n").unwrap();
    std::fs::write(cstrike.join("maps/tiny.bsp"), tiny_bsp()).unwrap();
    let mut host = RealClientHost::new(&root).unwrap();
    // Предусловие бага: cstrike в FS хоста ещё НЕ зарегистрирован.
    assert!(
        !host.fs.search_paths().iter().any(|sp| sp.filename.contains("cstrike")),
        "search_paths до загрузки: {:?}",
        host.fs.search_paths().iter().map(|s| &s.filename).collect::<Vec<_>>()
    );

    assert_eq!(host.load_world_model("tiny"), Ok(1));
    assert!(host.has_world_model());
    assert_eq!(host.world_model.as_ref().unwrap().name, "maps/tiny.bsp");
    // Регистрация реально произошла (не только direct-fallback):
    // cstrike теперь в search path FS хоста.
    assert!(
        host.fs
            .search_paths()
            .iter()
            .any(|sp| sp.filename.trim_end_matches('/').ends_with("/cstrike")),
        "search_paths после загрузки: {:?}",
        host.fs.search_paths().iter().map(|s| &s.filename).collect::<Vec<_>>()
    );

    // Идемпотентность: повторная загрузка не плодит дубли в search path.
    let n_before = host.fs.search_paths().len();
    assert_eq!(host.load_world_model("tiny"), Ok(1));
    assert_eq!(host.fs.search_paths().len(), n_before);
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn runtime_render_headless_update_screen_and_vid_mode() {
    let dir = temp_gamedir("render");
    let mut host = RealClientHost::new(&dir).unwrap();

    // initialized=false: update_screen не паникует и не вызывает GL
    // (счётчик вызовов растёт, кадров и рендерера нет).
    assert!(!host.own_cls.initialized);
    host.update_screen_engine();
    assert_eq!(host.screen_update_calls, 1);
    assert_eq!(host.gl_frames_drawn, 0);
    assert!(host.renderer.is_none());

    // initialized=true, но внешнего контекста нет (gl_enabled=false):
    // по-прежнему ни одного GL-вызова.
    host.own_cls.initialized = true;
    host.update_screen_engine();
    assert_eq!(host.screen_update_calls, 2);
    assert_eq!(host.gl_frames_drawn, 0);
    assert!(host.renderer.is_none());

    // Дефолтный viewport без окна и cvar'ов — 640x480, тинт белый.
    assert_eq!(host.effective_vid_size(), (640, 480));
    assert_eq!(host.quad_tint(), [1.0, 1.0, 1.0, 1.0]);
    host.register_cvar(&CvarSpec { name: "gl_quad_r", default: "0.25", flags: 0, description: "" });
    assert_eq!(host.quad_tint(), [0.25, 1.0, 1.0, 1.0]);

    // vid_check_changes: первая фиксация — не изменение; тот же режим — нет;
    // новый размер окна — изменение + сообщение; fullscreen-cvar тоже ловится.
    host.set_vid_size(800, 600);
    host.vid_check_changes();
    assert_eq!(host.stored_vid_mode, Some(VidMode { width: 800, height: 600, fullscreen: false, vsync: 0 }));
    assert_eq!(host.vid_mode_changes, 0);
    host.vid_check_changes();
    assert_eq!(host.vid_mode_changes, 0);
    host.set_vid_size(1024, 768);
    host.vid_check_changes();
    assert_eq!(host.vid_mode_changes, 1);
    assert!(host.messages.iter().any(|m| m.contains("VID_CheckChanges") && m.contains("1024x768")));
    host.register_cvar(&CvarSpec { name: "vid_fullscreen", default: "1", flags: 0, description: "" });
    host.vid_check_changes();
    assert_eq!(host.vid_mode_changes, 2);
    assert!(host.current_vid_mode().fullscreen);
    assert_eq!(host.vid_check_calls, 4);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn sync_external_cls_initialized_true_passes_init_gate_gl_disabled() {
    // STATE SYNC FIX: внешний cls с initialized=true, синкнутый в хост,
    // проходит init-gate в update_screen_engine. gl_enabled=false (дефолт)
    // => GL нет, но причина ровно "gl_disabled", а не "not_initialized".
    let dir = temp_gamedir("syncinit");
    let mut host = RealClientHost::new(&dir).unwrap();
    host.set_gl_enabled(false);
    let mut ext_cls = ClientStatic::default();
    ext_cls.initialized = true;
    ext_cls.demoplayback = true;
    host.sync_external_cls(&ext_cls);
    assert!(host.own_cls.initialized);
    assert!(host.own_cls.demoplayback);
    assert_eq!(host.render_skip_reason, None); // вызовов ещё не было

    host.update_screen_engine();
    assert_eq!(host.screen_update_calls, 1);
    assert_eq!(host.render_skip_reason, Some("gl_disabled"));
    assert_eq!(host.gl_frames_drawn, 0);
    assert!(host.renderer.is_none());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn sync_external_cls_initialized_false_blocks_render() {
    // STATE SYNC FIX: sync с initialized=false (wholesale: даже поверх
    // stale-true в own_cls) => gate блокирует с "not_initialized".
    let dir = temp_gamedir("syncuninit");
    let mut host = RealClientHost::new(&dir).unwrap();
    host.set_gl_enabled(false);
    host.own_cls.initialized = true; // stale
    let ext_cls = ClientStatic::default(); // initialized=false
    host.sync_external_cls(&ext_cls);
    assert!(!host.own_cls.initialized);

    host.update_screen_engine();
    assert_eq!(host.screen_update_calls, 1);
    assert_eq!(host.render_skip_reason, Some("not_initialized"));
    assert_eq!(host.gl_frames_drawn, 0);
    assert!(host.renderer.is_none());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn sync_external_roundtrip_after_cl_init_sets_own_initialized() {
    // STATE SYNC FIX roundtrip — сам баг: cl_init(host, ext_cls, ext_cl)
    // ставит initialized на ВНЕШНИЙ cls; own_cls хоста остаётся false —
    // пока host не синкнет. После sync_external_cls/cl own_* видят всё.
    let dir = temp_gamedir("syncrt");
    let mut host = RealClientHost::new(&dir).unwrap();
    let mut ext_cls = ClientStatic::default();
    let mut ext_cl = Client::default();
    cl_init(&mut host, &mut ext_cls, &mut ext_cl);
    assert!(ext_cls.initialized);
    assert!(!host.own_cls.initialized, "root cause: cl_init не трогает own_cls");

    host.own_cls.servername = "stale".to_string();
    host.sync_external_cls(&ext_cls);
    host.sync_external_cl(&ext_cl);
    assert!(host.own_cls.initialized);
    assert_eq!(host.own_cls.state, ConnState::Disconnected);
    assert_ne!(host.own_cls.servername, "stale"); // wholesale, не merge
    assert_eq!(host.own_cl.maxclients, 1);

    // Последующие host-side правки видны после повторного sync (кадр за кадром).
    ext_cls.framecount = 7;
    ext_cl.scr_fov = 110;
    host.sync_external_cls(&ext_cls);
    host.sync_external_cl(&ext_cl);
    assert_eq!(host.own_cls.framecount, 7);
    assert_eq!(host.own_cl.scr_fov, 110);

    // И gate теперь не "not_initialized" (gl по-прежнему выключен).
    host.update_screen_engine();
    assert_eq!(host.render_skip_reason, Some("gl_disabled"));
    std::fs::remove_dir_all(&dir).ok();
}

// ---- WORLD VIS FIX (W2-B019) ----------------------------------------------

/// Синтетическая мировая модель: один квад, узел с `node_numsurfaces`
/// поверхностями. Visframe везде 0, как у конвертированного BSP.
fn synth_quad_model(node_numsurfaces: usize) -> w3_b020::Model {
    let mut model = w3_b020::Model::default();
    model.name = "maps/synth.bsp".to_string();
    model.textures = vec![Some(w3_b020::TextureDef::new("synth", 64, 64, 7))];
    let mut surf = w3_b020::Surface::default();
    surf.visframe = 3;
    surf.texinfo = w3_b020::TexInfoDef {
        vecs: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]],
        texture: Some(0),
        flags: 0,
    };
    model.vertexes = vec![
        [0.0, 0.0, 0.0],
        [64.0, 0.0, 0.0],
        [64.0, 64.0, 0.0],
        [0.0, 64.0, 0.0],
    ];
    model.edges = vec![
        w3_b020::EdgeDef { v: [0, 1] },
        w3_b020::EdgeDef { v: [1, 2] },
        w3_b020::EdgeDef { v: [2, 3] },
        w3_b020::EdgeDef { v: [3, 0] },
    ];
    model.surfedges = vec![1, 2, 3, 4];
    surf.firstedge = 0;
    surf.numedges = 4;
    model.surfaces = vec![surf];
    model.leafs = vec![w3_b020::BspLeaf::default()]; // visframe 0, как BSP
    model.nodes = vec![w3_b020::BspNode {
        visframe: 0, // visframe 0, как BSP — корень серого экрана
        parent: None,
        children: [w3_b020::NodeRef::Leaf(0), w3_b020::NodeRef::Leaf(0)],
        firstsurface: 0,
        numsurfaces: node_numsurfaces,
        ..Default::default()
    }];
    model
}

#[test]
fn mark_all_visible_marks_nodes_and_leaves_then_draw_chains() {
    // Прямой хелпер: узлы/листья -> framecount, поверхности не тронуты.
    let mut m = synth_quad_model(1);
    w2_b019::mark_all_visible(&mut m, 9);
    assert_eq!(m.nodes[0].visframe, 9);
    assert!(m.leafs.iter().all(|l| l.visframe == 9));
    assert_eq!(m.surfaces[0].visframe, 3, "walk, а не mark, ставит surface.visframe");

    // Полный путь кадра: модель с visframe=0 у корня обязана чейниться
    // (раньше recursive_inner отсекал её целиком -> серый clear).
    let dir = temp_gamedir("worldvis");
    let mut host = RealClientHost::new(&dir).unwrap();
    host.own_cls.framecount = 41;
    host.set_world_model(Some(synth_quad_model(1)));
    assert!(host.prepare_world_surfaces(), "prep err: {:?}", host.world_last_error);
    let rd = host.compute_frame_refdef();
    let mut rec = w3_b020::RecordingGl::new();
    assert!(host.draw_world_frame_with(&mut rec, &rd, 640, 480), "draw err: {:?}", host.world_last_error);
    assert_eq!(host.world_frames_drawn, 1);
    assert_eq!(host.world_draw_errors, 0);
    assert_eq!(rec.count_matching(|c| matches!(c, w3_b020::GlCall::BeginPolygon)), 1);
    assert!(rec.count_matching(|c| matches!(c, w3_b020::GlCall::Vertex3fv(_))) >= 3);
    let m = host.world_model.as_ref().unwrap();
    assert_eq!(m.nodes[0].visframe, 42); // framecount = own(41)+1
    assert_eq!(m.leafs[0].visframe, 42);
    assert_eq!(host.world_last_error, None, "цепочка непуста — диагностики нуля быть не должно");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn tiny_bsp_draw_uploads_placeholder_texture_and_builds_lightmap() {
    // WORLD VIS FIX B: load без GL-контекста (gl_enabled=false) НЕ грузит
    // текстуры (остаётся no-op headless), первый кадр с бэкендом грузит
    // плейсхолдер и строит lightmap. Конвертированный tiny.bsp при этом
    // имеет visframe=0 — кадр обязан нарисоваться (фикс A на живом BSP).
    let dir = temp_gamedir("worldtex");
    std::fs::create_dir_all(dir.join("maps")).unwrap();
    std::fs::write(dir.join("maps/tiny.bsp"), tiny_bsp()).unwrap();
    let mut host = RealClientHost::new(&dir).unwrap();
    assert_eq!(host.load_world_model("tiny"), Ok(1));
    assert!(host.has_world_model());
    assert_eq!(
        host.world_model.as_ref().unwrap().textures[0].as_ref().unwrap().gl_texturenum,
        0,
        "без контекста load текстуру не грузит"
    );

    let rd = host.compute_frame_refdef();
    let mut rec = w3_b020::RecordingGl::new();
    assert!(host.draw_world_frame_with(&mut rec, &rd, 640, 480), "draw err: {:?}", host.world_last_error);
    assert_eq!(host.world_frames_drawn, 1);
    let m = host.world_model.as_ref().unwrap();
    let tex = m.textures[0].as_ref().unwrap();
    assert_ne!(tex.gl_texturenum, 0, "placeholder загружен на первом кадре");
    // Плейсхолдер "brick" 16x16 RGBA = 1024 байта через load_texture_internal.
    assert!(
        rec.calls.iter().any(|c| matches!(c,
            w3_b020::GlCall::LoadTextureInternal { name, w, h, len }
            if name == "brick" && *w == 16 && *h == 16 && *len == 1024)),
        "calls: {:?}",
        rec.calls.iter().filter(|c| matches!(c, w3_b020::GlCall::LoadTextureInternal { .. })).collect::<Vec<_>>()
    );
    // Lightmaps построены тем же кадром (tiny.bsp имеет lightdata).
    assert_ne!(host.lightmap_textures.textures[0], 0, "gl_build_lightmaps залил *lightmap0");
    assert!(m.nodes.iter().all(|n| n.visframe == 1), "mark_all_visible после билда lightmaps");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn walk_zero_chained_surfaces_sets_diagnostic() {
    // WORLD VIS FIX D: поверхности есть, но узел их не несёт (numsurfaces=0)
    // -> walk чейнит 0 -> world_last_error с точным текстом диагностики,
    // кадр при этом Ok (draw_texture_chains по пустым цепочкам не падает).
    let dir = temp_gamedir("worldzero");
    let mut host = RealClientHost::new(&dir).unwrap();
    host.set_world_model(Some(synth_quad_model(0)));
    let rd = host.compute_frame_refdef();
    let mut rec = w3_b020::RecordingGl::new();
    assert!(host.draw_world_frame_with(&mut rec, &rd, 640, 480));
    assert_eq!(host.world_frames_drawn, 1);
    assert_eq!(
        host.world_last_error.as_deref(),
        Some("walk chained 0 surfaces (visframe/frustum?)")
    );
    std::fs::remove_dir_all(&dir).ok();
}
