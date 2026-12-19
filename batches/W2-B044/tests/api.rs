use std::mem::{offset_of, size_of};
use std::os::raw::c_int;
use w2_b044::*;

// ---------- helpers: сборка бинарных заголовков ----------

fn set_i32(buf: &mut [u8], off: usize, v: i32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
fn set_f32(buf: &mut [u8], off: usize, v: f32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
fn get_i32(buf: &[u8], off: usize) -> i32 {
    i32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

/// Студио-буфер: заголовок + 2 bodypart (nummodels 2 и 3) + seqdesc на 512.
fn make_studio_buffer(seq_frames: i32) -> Vec<u8> {
    let mut buf = vec![0u8; 1024];
    set_i32(&mut buf, 4, STUDIO_VERSION);
    set_i32(&mut buf, 72, 1024); // length
    // bbmin @112, bbmax @124
    set_f32(&mut buf, 112, -2.0);
    set_f32(&mut buf, 116, -3.0);
    set_f32(&mut buf, 120, -4.0);
    set_f32(&mut buf, 124, 2.0);
    set_f32(&mut buf, 128, 3.0);
    set_f32(&mut buf, 132, 4.0);
    set_i32(&mut buf, 136, 0x1234); // flags
    set_i32(&mut buf, 140, 1); // numbones = 1
    set_i32(&mut buf, 164, 1); // numseq = 1
    set_i32(&mut buf, 168, 512); // seqindex
    set_i32(&mut buf, 172, 1); // numseqgroups = 1
    set_i32(&mut buf, 204, 2); // numbodyparts
    set_i32(&mut buf, 208, 300); // bodypartindex
    // bodypart[0].nummodels @300+64, bodypart[1] @376+64 (stride 76)
    set_i32(&mut buf, 300 + 64, 2);
    set_i32(&mut buf, 376 + 64, 3);
    // seqdesc @512: flags @+36, numframes @+56
    set_i32(&mut buf, 512 + 36, 0x0001);
    set_i32(&mut buf, 512 + 56, seq_frames);
    buf
}

fn make_sprite_buffer() -> Vec<u8> {
    let mut buf = vec![0u8; 64];
    set_i32(&mut buf, 0, IDSPRITEHEADER);
    set_i32(&mut buf, 4, SPRITE_VERSION);
    set_i32(&mut buf, 8, 1); // type
    set_i32(&mut buf, 12, 2); // texFormat
    set_i32(&mut buf, 16, 33); // boundingradius
    set_i32(&mut buf, 20, 100); // bounds[0]
    set_i32(&mut buf, 24, 50); // bounds[1]
    set_i32(&mut buf, 28, 7); // numframes
    set_i32(&mut buf, 32, 1); // facetype
    set_i32(&mut buf, 36, 0); // synctype
    buf
}

// ---------- svc_strings / статус ----------

#[test]
fn svc_strings_table() {
    assert_eq!(svc_strings.len(), 256);
    assert_eq!(SVC_STRING_COUNT, 64);
    assert_eq!(svc_string_name(0), Some("svc_bad"));
    assert_eq!(svc_string_name(9), Some("svc_stufftext"));
    assert_eq!(svc_string_name(45), Some("svc_customization"));
    assert_eq!(svc_string_name(46), Some("svc_unused46"));
    assert_eq!(svc_string_name(63), Some("svc_unused63"));
    assert_eq!(svc_string_name(64), None);
    assert_eq!(svc_string_name(255), None);
    assert_eq!(svc_string_name(1000), None);
    assert_eq!(svc_strings.iter().filter(|s| s.is_some()).count(), 64);
}

#[test]
fn status_predicates_dedicated() {
    // C: CL_IsInGame — единственная true.
    assert_eq!(CL_Active(), FALSE);
    assert_eq!(CL_IsInGame(), TRUE);
    assert_eq!(CL_IsInMenu(), FALSE);
    assert_eq!(CL_IsInConsole(), FALSE);
    assert_eq!(CL_IsIntermission(), FALSE);
    assert_eq!(CL_IsPlaybackDemo(), FALSE);
    assert_eq!(CL_DisableVisibility(), FALSE);
    assert_eq!(CL_IsBackgroundDemo(), FALSE);
    assert_eq!(CL_IsBackgroundMap(), FALSE);
    assert_eq!(size_of::<qboolean>(), 4);
    assert_eq!(bool::from(CL_IsInGame()), true);

    let st = dedicated_status();
    assert_eq!(st.active, FALSE);
    assert_eq!(st.is_in_game, TRUE);
    let line = st.to_line();
    assert!(line.starts_with("dedicated: active=false in_game=true"), "{}", line);
}

// ---------- заглушки: константные возвраты ----------

#[test]
fn stub_return_values() {
    assert_eq!(CL_GetMaxClients(), 0);
    assert_eq!(UI_CreditsActive(), FALSE);
    assert_eq!(R_CreateDecalList(std::ptr::null_mut(), TRUE), 0);
    assert_eq!(S_GetCurrentStaticSounds(std::ptr::null_mut(), 8), 0);
    assert_eq!(S_GetCurrentDynamicSounds(std::ptr::null_mut(), 8), 0);
    assert_eq!(S_StreamGetCurrentState(std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()), FALSE);
    assert_eq!(pfnDrawConsoleString(1, 2, "x"), 0);
    assert!(GL_TextureData(0).is_null());
    assert!(R_FindTexFilter("x").is_null());
    // тела не падают
    Con_Print("hi");
    CL_ProcessFile(TRUE, "f");
    CL_Init();
    Key_Init();
    IN_Init();
    CL_Drop();
    CL_ClearEdicts();
    Key_SetKeyDest(0);
    UI_SetActiveMenu(TRUE);
    CL_WriteMessageHistory();
    Host_ClientFrame();
    R_ClearAllDecals();
    S_StopSound(0, 0, "s");
    Touch_InitConfig();
    CL_Disconnect();
    CL_Shutdown();
    R_ClearStaticEntities();
    Host_Credits();
    GL_FreeImage("t");
    S_StopBackgroundTrack();
    SCR_BeginLoadingPlaque(FALSE);
    S_StopAllSounds();
    Con_NPrintf(0, "%s");
    Con_NXPrintf(std::ptr::null_mut(), "%s");
    SCR_CheckStartupVids();
    pfnDrawSetTextColor(1.0, 0.0, 0.0);
    pfnDrawConsoleStringLen("x", std::ptr::null_mut(), std::ptr::null_mut());
    CL_Crashed();
    CL_WarnLostSplitPacket();
}

// ---------- Host_InputFrame / front-end ----------

#[derive(Default)]
struct CountingCommands {
    queued: Vec<String>,
    executed: usize,
}
impl CommandSink for CountingCommands {
    fn queue_command(&mut self, line: &str) {
        self.queued.push(line.to_string());
    }
    fn execute_buffer(&mut self) {
        self.executed += 1;
    }
}
impl CommandBufferSink for CountingCommands {
    fn cbuf_execute(&mut self) {
        self.execute_buffer();
    }
}

#[test]
fn host_input_frame_delegates_to_cbuf_execute() {
    let mut c: CountingCommands = Default::default();
    Host_InputFrame(&mut c);
    Host_InputFrame(&mut c);
    assert_eq!(c.executed, 2);
}

#[test]
fn parse_console_line_cases() {
    assert_eq!(parse_console_line("status\n"), Some("status"));
    assert_eq!(parse_console_line("quit\r\n"), Some("quit"));
    assert_eq!(parse_console_line("quit\r"), Some("quit"));
    assert_eq!(parse_console_line("\n"), None);
    assert_eq!(parse_console_line("\r\n"), None);
    assert_eq!(parse_console_line(""), None);
    assert_eq!(parse_console_line("  map x "), Some("  map x "));
}

#[test]
fn frontend_console_loop_and_status() {
    let input = VecInputSource::new(vec![
        "status\n".into(),
        "\n".into(),
        "map dm1\r\n".into(),
        "quit".into(),
    ]);
    let mut fe = DedicatedFrontEnd::new(input, VecPrintSink::default(), CountingCommands::default());
    fe.host_input_frame(); // Cbuf_Execute без команд
    let n = fe.run_console_loop();
    assert_eq!(n, 3);
    fe.print_status();

    let (_input, print, commands) = fe.into_parts();
    assert_eq!(commands.executed, 1 + 3); // host_input_frame + по строке
    assert_eq!(
        commands.queued,
        vec!["status".to_string(), "map dm1".to_string(), "quit".to_string()]
    );
    assert_eq!(print.lines.len(), 1);
    assert!(print.lines[0].contains("in_game=true"), "{}", print.lines[0]);
}

#[test]
fn noop_command_buffer_sink() {
    let mut fe = DedicatedFrontEnd::new(
        VecInputSource::new(vec!["x".into()]),
        NullPrintSink,
        NoopCommandBuffer,
    );
    assert_eq!(fe.run_console_loop(), 1);
    fe.print_status();
}

// ---------- BoundPoly / Subdivide ----------

fn quad_texinfo(w: u32, h: u32) -> Option<mtexinfo_t> {
    Some(mtexinfo_t {
        vecs: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]],
        mipadjust: 0.0,
        texture: Some(texture_t { name: [0; 16], width: w, height: h }),
        flags: 0,
    })
}

#[test]
fn bound_poly_cases() {
    let verts = [[-1.0, 2.0, 0.0], [3.0, -4.0, 5.0], [0.0, 0.0, -9.0]];
    let (mut mins, mut maxs) = ([0.0; 3], [0.0; 3]);
    BoundPoly(3, &verts, &mut mins, &mut maxs);
    assert_eq!(mins, [-1.0, -4.0, -9.0]);
    assert_eq!(maxs, [3.0, 2.0, 5.0]);

    // numverts=0: сентинелы C остаются.
    BoundPoly(0, &verts, &mut mins, &mut maxs);
    assert_eq!(mins, [99999.0; 3]);
    assert_eq!(maxs, [-99999.0; 3]);
}

#[test]
fn subdivide_small_quad_terminal_poly() {
    let mut face = msurface_t {
        flags: 0,
        texinfo: quad_texinfo(64, 64),
        ..Default::default()
    };
    let mut verts = [[0.0f32; 3]; SUBDIVIDE_SIZE];
    verts[0] = [0.0, 0.0, 0.0];
    verts[1] = [10.0, 0.0, 0.0];
    verts[2] = [10.0, 10.0, 0.0];
    verts[3] = [0.0, 10.0, 0.0];
    let world = world_static_t::default();
    assert_eq!((world.lm_sample_size, world.block_size), (16, 128));

    SubdividePolygon_r(&mut face, 4, &mut verts, &world).unwrap();
    assert_eq!(face.polys.len(), 1);
    let poly = &face.polys[0];
    assert_eq!(poly.numverts, 6); // 4 + центр и дубликат
    assert_eq!(poly.verts.len(), 6);
    // центр — центроид квада
    assert_eq!(poly.verts[0][0..3], [5.0, 5.0, 0.0]);
    // вершины 1..=4 совпадают с входом, последняя — копия первой
    assert_eq!(poly.verts[1][0..3], [0.0, 0.0, 0.0]);
    assert_eq!(poly.verts[4][0..3], [0.0, 10.0, 0.0]);
    assert_eq!(poly.verts[5], poly.verts[1]);
    // s/t для вершины (10,10): vecs — единичные, текстура 64
    assert_eq!(poly.verts[3][3], 10.0 / 64.0);
    assert_eq!(poly.verts[3][4], 10.0 / 64.0);
}

#[test]
fn subdivide_turb_skips_lightmap_coords() {
    let mut face = msurface_t {
        flags: SURF_DRAWTURB,
        texinfo: quad_texinfo(64, 64),
        ..Default::default()
    };
    let mut verts = [[0.0f32; 3]; SUBDIVIDE_SIZE];
    verts[0] = [0.0, 0.0, 0.0];
    verts[1] = [5.0, 0.0, 0.0];
    verts[2] = [5.0, 5.0, 0.0];
    verts[3] = [0.0, 5.0, 0.0];
    SubdividePolygon_r(&mut face, 4, &mut verts, &world_static_t::default()).unwrap();
    let poly = &face.polys[0];
    // TURB: s/t без деления на текстуру, lightmap-coords нулевые
    // (poly.verts[3] — входная вершина (5,5), индекс со сдвигом +1 из-за центра)
    assert_eq!(poly.verts[3][3], 5.0);
    assert_eq!(poly.verts[3][4], 5.0);
    assert_eq!(poly.verts[3][5], 0.0);
    assert_eq!(poly.verts[3][6], 0.0);
    assert_eq!(poly.flags, SURF_DRAWTURB);
}

#[test]
fn subdivide_large_quad_cuts_and_too_many_errors() {
    let mut face = msurface_t {
        flags: 0,
        texinfo: quad_texinfo(256, 256),
        ..Default::default()
    };
    let mut verts = [[0.0f32; 3]; SUBDIVIDE_SIZE];
    verts[0] = [-100.0, -100.0, 0.0];
    verts[1] = [100.0, -100.0, 0.0];
    verts[2] = [100.0, 100.0, 0.0];
    verts[3] = [-100.0, 100.0, 0.0];
    SubdividePolygon_r(&mut face, 4, &mut verts, &world_static_t::default()).unwrap();
    assert!(face.polys.len() >= 2, "ожидалось разрезание, polys={}", face.polys.len());
    for p in &face.polys {
        assert!(p.numverts >= 6);
        assert!(p.verts.iter().all(|v| v.iter().all(|c| c.is_finite())));
    }

    // > SUBDIVIDE_SIZE-4 вершин — бывший Host_Error
    let err = SubdividePolygon_r(&mut face, 61, &mut verts, &world_static_t::default()).unwrap_err();
    assert_eq!(err, SubdivideError::TooManyVerts { numverts: 61 });
    assert_eq!(
        err.to_string(),
        "Mod_SubdividePolygon: too many vertexes on face ( 61 )\n"
    );
}

#[test]
fn gl_subdivide_surface_from_edges() {
    // loadmodel: 4 вершины-квад 8x8, ребра по кругу (одно — обратное, lindex<0)
    let mut loadmodel = Model::default();
    loadmodel.vertexes = vec![
        mvertex_t { position: [0.0, 0.0, 0.0] },
        mvertex_t { position: [8.0, 0.0, 0.0] },
        mvertex_t { position: [8.0, 8.0, 0.0] },
        mvertex_t { position: [0.0, 8.0, 0.0] },
    ];
    loadmodel.edges = vec![
        medge_t { v: [0, 0], cachededgeoffset: 0 }, // dummy edge 0
        medge_t { v: [0, 1], cachededgeoffset: 0 },
        medge_t { v: [1, 2], cachededgeoffset: 0 },
        medge_t { v: [2, 3], cachededgeoffset: 0 },
        medge_t { v: [0, 3], cachededgeoffset: 0 },
    ];
    loadmodel.surfedges = vec![1, 2, 3, -4]; // -4 → edges[4].v[1] == 3 (вершина (0,8))
    let mut face = msurface_t {
        firstedge: 0,
        numedges: 4,
        texinfo: quad_texinfo(64, 64),
        ..Default::default()
    };
    GL_SubdivideSurface(&mut face, &loadmodel, &world_static_t::default()).unwrap();
    assert_eq!(face.polys.len(), 1);
    assert_eq!(face.polys[0].verts[4][0..3], [0.0, 8.0, 0.0]);
}

// ---------- layout заголовков ----------

#[test]
fn header_layout_matches_c() {
    assert_eq!(size_of::<studiohdr_t>(), 244);
    assert_eq!(offset_of!(studiohdr_t, bbmin), 112);
    assert_eq!(offset_of!(studiohdr_t, flags), 136);
    assert_eq!(offset_of!(studiohdr_t, numbodyparts), 204);
    assert_eq!(offset_of!(studiohdr_t, bodypartindex), 208);
    assert_eq!(offset_of!(studiohdr_t, transitionindex), 240);

    assert_eq!(size_of::<mstudiobodyparts_t>(), 76);
    assert_eq!(offset_of!(mstudiobodyparts_t, nummodels), 64);

    assert_eq!(size_of::<mstudioseqdesc_t>(), 176);
    assert_eq!(offset_of!(mstudioseqdesc_t, flags), 36);
    assert_eq!(offset_of!(mstudioseqdesc_t, numframes), 56);
    assert_eq!(offset_of!(mstudioseqdesc_t, nextseq), 172);

    assert_eq!(size_of::<dsprite_t>(), 40);
    assert_eq!(offset_of!(dsprite_t, bounds), 20);
    assert_eq!(offset_of!(dsprite_t, numframes), 28);
    assert_eq!(offset_of!(dsprite_t, synctype), 36);

    // без frames[1] (в C полная msprite_t больше): short,short + 6 int = 28
    assert_eq!(size_of::<msprite_t>(), 28);
    assert_eq!(SUBDIVIDE_SIZE, 64);
    assert_eq!(VERTEXSIZE, 7);
    assert_eq!(SURF_DRAWTURB, 1 << 4);
    assert_eq!(STUDIO_STATIC, 0x8000);
    assert_eq!(IDSTUDIOHEADER, 0x5453_4449u32 as c_int); // 'T'<<24|'S'<<16|'D'<<8|'I'
    assert_eq!(IDSPRITEHEADER, 0x5053_4449u32 as c_int);
}

#[test]
fn radius_from_bounds_mathlib() {
    // corner = (max(|-2|,|2|), max(|-3|,|3|), max(|-4|,|4|)) = (2,3,4), длина sqrt(29)
    let r = RadiusFromBounds(&[-2.0, -3.0, -4.0], &[2.0, 3.0, 4.0]);
    assert!((r - 29f32.sqrt()).abs() < 1e-6);
    // берётся большее по модулю из mins/maxs
    let r = RadiusFromBounds(&[-6.0, 0.0, 0.0], &[1.0, 0.0, 0.0]);
    assert_eq!(r, 6.0);
}

// ---------- studio ----------

#[test]
fn studio_header_version_check() {
    let mut buf = vec![0u8; 64];
    set_i32(&mut buf, 4, STUDIO_VERSION);
    assert!(R_StudioLoadHeader("a.mdl", &buf).is_ok());

    set_i32(&mut buf, 4, 9);
    let err = R_StudioLoadHeader("a.mdl", &buf).unwrap_err();
    assert_eq!(
        err,
        StudioLoadError::WrongVersion { model: "a.mdl".into(), version: 9 }
    );
    assert_eq!(
        err.to_string(),
        "a.mdl has wrong version number (9 should be 10)\n"
    );

    assert!(matches!(
        R_StudioLoadHeader("a.mdl", &[]),
        Err(StudioLoadError::Truncated { .. })
    ));
}

#[test]
fn studio_body_variations_product() {
    let buf = make_studio_buffer(30);
    assert_eq!(R_StudioBodyVariations(&buf), 2 * 3);
    assert_eq!(R_StudioBodyVariations(&[]), 0);
}

#[test]
fn studio_load_happy_and_static_hack() {
    let buf = make_studio_buffer(30);
    let src = Model { name: "barney.mdl".into(), ..Default::default() };
    let mut loadmodel = Model { name: "load.mdl".into(), ..Default::default() };
    let mut loaded = TRUE; // сбросится в false в начале, потом true
    Mod_LoadStudioModel(&src, &mut loadmodel, &buf, Some(&mut loaded)).unwrap();

    assert_eq!(loaded, TRUE);
    // квирк C: приёмник — loadmodel, имя пула из ЕГО имени
    assert_eq!(loadmodel.r#type, modtype_t::mod_studio);
    assert_eq!(loadmodel.mempool.as_deref(), Some("^2load.mdl^7"));
    assert_eq!(loadmodel.cache_data.len(), 1024);
    assert_eq!(loadmodel.mins, [-2.0, -3.0, -4.0]);
    assert_eq!(loadmodel.maxs, [2.0, 3.0, 4.0]);
    assert_eq!(loadmodel.flags, 0x1234);
    assert_eq!(loadmodel.numframes, 6); // 2 * 3 variations
    assert!((loadmodel.radius - 29f32.sqrt()).abs() < 1e-6);
    // static-хак: seqdesc.flags в КОПИИ получил STUDIO_STATIC
    assert_eq!(get_i32(&loadmodel.cache_data, 512 + 36), 0x0001 | STUDIO_STATIC);
}

#[test]
fn studio_load_no_static_hack_for_other_frames() {
    let buf = make_studio_buffer(2);
    let src = Model { name: "x.mdl".into(), ..Default::default() };
    let mut loadmodel = Model::default();
    Mod_LoadStudioModel(&src, &mut loadmodel, &buf, None).unwrap();
    assert_eq!(get_i32(&loadmodel.cache_data, 512 + 36), 0x0001);
}

#[test]
fn studio_load_wrong_version_keeps_type_and_pool() {
    // Квирк C: type/mempool выставлены ДО проверки заголовка.
    let mut buf = make_studio_buffer(30);
    set_i32(&mut buf, 4, 42);
    let src = Model { name: "bad.mdl".into(), ..Default::default() };
    let mut loadmodel = Model { name: "load.mdl".into(), ..Default::default() };
    let mut loaded = TRUE;
    let err = Mod_LoadStudioModel(&src, &mut loadmodel, &buf, Some(&mut loaded)).unwrap_err();
    assert_eq!(err.to_string(), "bad.mdl has wrong version number (42 should be 10)\n");
    assert_eq!(loaded, FALSE);
    assert_eq!(loadmodel.r#type, modtype_t::mod_studio);
    assert_eq!(loadmodel.mempool.as_deref(), Some("^2load.mdl^7"));
    assert!(loadmodel.cache_data.is_empty());
}

#[test]
fn studio_unload_guards_and_clear() {
    // не-studio: no-op
    let mut m = Model { name: "keep".into(), r#type: modtype_t::mod_brush, ..Default::default() };
    Mod_UnloadStudioModel(&mut m);
    assert_eq!(m.name, "keep");

    // studio без данных: no-op (пул не тронут)
    let mut m = Model {
        name: "keep".into(),
        r#type: modtype_t::mod_studio,
        mempool: Some("pool".into()),
        ..Default::default()
    };
    Mod_UnloadStudioModel(&mut m);
    assert_eq!(m.mempool.as_deref(), Some("pool"));

    // studio с данными: полный сброс (Q_memset)
    let buf = make_studio_buffer(30);
    let src = Model { name: "s.mdl".into(), ..Default::default() };
    let mut loadmodel = Model { name: "load.mdl".into(), ..Default::default() };
    Mod_LoadStudioModel(&src, &mut loadmodel, &buf, None).unwrap();
    Mod_UnloadStudioModel(&mut loadmodel);
    assert_eq!(loadmodel.r#type, modtype_t::mod_bad);
    assert!(loadmodel.name.is_empty());
    assert!(loadmodel.mempool.is_none());
    assert!(loadmodel.cache_data.is_empty());
}

// ---------- sprite ----------

#[test]
fn sprite_load_happy() {
    let buf = make_sprite_buffer();
    let mut model = Model { name: "sp.spr".into(), ..Default::default() };
    let mut loaded = FALSE;
    Mod_LoadSpriteModel(&mut model, &buf, Some(&mut loaded), 0).unwrap();

    assert_eq!(loaded, TRUE);
    assert_eq!(model.r#type, modtype_t::mod_sprite);
    assert_eq!(model.mempool.as_deref(), Some("^2sp.spr^7"));
    assert_eq!(model.numframes, 7);
    // bounds: mins=-b/2, maxs=b/2 (целочисленно)
    assert_eq!(model.mins, [-50.0, -50.0, -25.0]);
    assert_eq!(model.maxs, [50.0, 50.0, 25.0]);

    let ps = model.cache_sprite.expect("sprite extradata");
    assert_eq!(ps.r#type, 1);
    assert_eq!(ps.tex_format, 2);
    // квирк C: в конце загрузки psprite->numframes зануляется
    assert_eq!(ps.numframes, 0);
    assert_eq!(ps.radius, 33);
    assert_eq!(ps.facecull, 1);
    assert_eq!(ps.synctype, 0);
    assert_eq!(ps.maxwidth, 0);
}

#[test]
fn sprite_load_errors_keep_type_quirk() {
    // Неверный ident: type уже выставлен в mod_sprite (C-порядок строк).
    let mut buf = make_sprite_buffer();
    set_i32(&mut buf, 0, 0x11223344);
    let mut model = Model { name: "bad.spr".into(), ..Default::default() };
    let mut loaded = TRUE;
    let err = Mod_LoadSpriteModel(&mut model, &buf, Some(&mut loaded), 0).unwrap_err();
    assert_eq!(loaded, FALSE);
    assert_eq!(model.r#type, modtype_t::mod_sprite);
    assert_eq!(
        err.to_string(),
        format!("bad.spr has wrong id ({:x} should be {:x})\n", 0x11223344u32, IDSPRITEHEADER as u32)
    );
    assert!(model.cache_sprite.is_none());

    // Неверная версия
    let mut buf = make_sprite_buffer();
    set_i32(&mut buf, 4, 99);
    let mut model = Model { name: "bad.spr".into(), ..Default::default() };
    let err = Mod_LoadSpriteModel(&mut model, &buf, None, 0).unwrap_err();
    assert_eq!(err.to_string(), "bad.spr has wrong version number (99 should be 2)\n");

    // Короткий буфер
    let mut model = Model::default();
    assert!(matches!(
        Mod_LoadSpriteModel(&mut model, &[0u8; 10], None, 0),
        Err(SpriteLoadError::Truncated { .. })
    ));
}

#[test]
fn sprite_unload_guards_and_clear() {
    // не-sprite: no-op
    let mut m = Model { name: "keep".into(), r#type: modtype_t::mod_studio, ..Default::default() };
    Mod_UnloadSpriteModel(&mut m);
    assert_eq!(m.name, "keep");

    // sprite без extradata: ранний выход, пул НЕ освобождается (как в C)
    let mut m = Model {
        r#type: modtype_t::mod_sprite,
        mempool: Some("p".into()),
        ..Default::default()
    };
    Mod_UnloadSpriteModel(&mut m);
    assert_eq!(m.mempool.as_deref(), Some("p"));

    // полный путь
    let buf = make_sprite_buffer();
    let mut model = Model { name: "sp.spr".into(), ..Default::default() };
    Mod_LoadSpriteModel(&mut model, &buf, None, 0).unwrap();
    Mod_UnloadSpriteModel(&mut model);
    assert_eq!(model.r#type, modtype_t::mod_bad);
    assert!(model.cache_sprite.is_none());
    assert!(model.mempool.is_none());
}
