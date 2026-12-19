//! ENTITY RENDER: synthetic сущность через реальный список W2-B018 →
//! адаптеры → студийный (W3-B023) и спрайтовый (W3-B021) пути с
//! recording-бэкендами. Assert: вершины/квады смещены ровно на origin.

use w2_b018::*;
use w3_b021 as spr;
use w3_b023 as stu;

// ================= synthetic .mdl (1 кость, 1 треугольник) ================
// Минимальный .mdl по образцу W3-B023 synth_mdl (полный путь парсинга),
// но треугольник с вершинами (0,0,0)/(10,0,0)/(0,10,0) и bone value 0.

fn put_i32(b: &mut [u8], off: usize, v: i32) {
    b[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
fn put_f32(b: &mut [u8], off: usize, v: f32) {
    put_i32(b, off, v.to_bits() as i32);
}
fn put_str(b: &mut [u8], off: usize, s: &str) {
    b[off..off + s.len()].copy_from_slice(s.as_bytes());
}

fn synth_mdl() -> Vec<u8> {
    let mut b = vec![0u8; 244];
    let bone_off = b.len();
    b.resize(b.len() + 112, 0);
    put_str(&mut b, bone_off, "root");
    put_i32(&mut b, bone_off + 32, -1);
    for j in 0..6 {
        put_i32(&mut b, bone_off + 40 + 4 * j, -1);
        put_f32(&mut b, bone_off + 88 + 4 * j, 1.0);
    }
    let seq_off = b.len();
    b.resize(b.len() + 176, 0);
    put_str(&mut b, seq_off, "idle");
    put_f32(&mut b, seq_off + 32, 30.0);
    put_i32(&mut b, seq_off + 36, stu::STUDIO_LOOPING);
    put_i32(&mut b, seq_off + 56, 1);
    put_f32(&mut b, seq_off + 96, -10.0);
    put_f32(&mut b, seq_off + 100, -10.0);
    put_f32(&mut b, seq_off + 108, 10.0);
    put_f32(&mut b, seq_off + 112, 10.0);
    put_f32(&mut b, seq_off + 116, 20.0);
    put_i32(&mut b, seq_off + 120, 1);
    let anim_off = b.len();
    put_i32(&mut b, seq_off + 124, anim_off as i32);
    b.resize(b.len() + 12, 0);
    let bp_off = b.len();
    b.resize(b.len() + 76, 0);
    put_str(&mut b, bp_off, "bp");
    put_i32(&mut b, bp_off + 64, 1);
    put_i32(&mut b, bp_off + 68, 1);
    let sub_off = b.len();
    put_i32(&mut b, bp_off + 72, sub_off as i32);
    b.resize(b.len() + 112, 0);
    put_str(&mut b, sub_off, "sub");
    put_f32(&mut b, sub_off + 68, 1.0);
    put_i32(&mut b, sub_off + 72, 1);
    put_i32(&mut b, sub_off + 80, 3);
    put_i32(&mut b, sub_off + 92, 3);
    let mesh_off = b.len();
    put_i32(&mut b, sub_off + 76, mesh_off as i32);
    b.resize(b.len() + 20, 0);
    put_i32(&mut b, mesh_off, 1);
    put_i32(&mut b, mesh_off + 8, 0);
    put_i32(&mut b, mesh_off + 12, 3);
    let vert_off = b.len();
    put_i32(&mut b, sub_off + 88, vert_off as i32);
    for v in [[0f32, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]] {
        for a in 0..3 {
            b.extend_from_slice(&v[a].to_le_bytes());
        }
    }
    let vbone_off = b.len();
    put_i32(&mut b, sub_off + 84, vbone_off as i32);
    b.extend_from_slice(&[0, 0, 0]);
    let norm_off = b.len();
    put_i32(&mut b, sub_off + 100, norm_off as i32);
    for _ in 0..3 {
        for v in [0f32, 0.0, 1.0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
    }
    let nbone_off = b.len();
    put_i32(&mut b, sub_off + 96, nbone_off as i32);
    b.extend_from_slice(&[0, 0, 0]);
    let tri_off = b.len();
    put_i32(&mut b, mesh_off + 4, tri_off as i32);
    for s in [3i16, 0, 0, 0, 0, 1, 1, 10, 0, 2, 2, 0, 10, 0] {
        b.extend_from_slice(&s.to_le_bytes());
    }
    let tex_off = b.len();
    b.resize(b.len() + 80, 0);
    put_str(&mut b, tex_off, "tex.bmp");
    put_i32(&mut b, tex_off + 68, 64);
    put_i32(&mut b, tex_off + 72, 64);
    put_i32(&mut b, tex_off + 76, 7);
    let skin_off = b.len();
    b.extend_from_slice(&0i16.to_le_bytes());
    put_i32(&mut b, 0, stu::IDSTUDIOHEADER);
    put_i32(&mut b, 4, stu::STUDIO_VERSION);
    put_str(&mut b, 8, "synth.mdl");
    let total_len = b.len() as i32;
    put_i32(&mut b, 72, total_len);
    let pairs: [(usize, i32, i32); 10] = [
        (0, 1, bone_off as i32),
        (2, 0, 0),
        (4, 0, 0),
        (6, 1, seq_off as i32),
        (8, 1, 0),
        (10, 1, tex_off as i32),
        (16, 1, bp_off as i32),
        (18, 0, 0),
        (20, 0, 0),
        (24, 0, 0),
    ];
    for (i, n, o) in pairs {
        put_i32(&mut b, 140 + 4 * i, n);
        put_i32(&mut b, 140 + 4 * (i + 1), o);
    }
    put_i32(&mut b, 140 + 4 * 12, tex_off as i32 + 80);
    put_i32(&mut b, 140 + 4 * 13, 1);
    put_i32(&mut b, 140 + 4 * 14, 1);
    put_i32(&mut b, 140 + 4 * 15, skin_off as i32);
    b
}

fn approx(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}
fn v_approx(a: &[f32; 3], b: &[f32; 3]) -> bool {
    approx(a[0], b[0]) && approx(a[1], b[1]) && approx(a[2], b[2])
}

/// Собираем настоящий `w3_b023::EntityLite` из Lite-снапшота (1:1 по полям;
/// attachment/player дефолтные — их у ClEntity нет).
fn lite_to_entity_lite(l: &EntityLiteLite) -> stu::EntityLite {
    stu::EntityLite {
        origin: l.origin,
        angles: l.angles,
        index: l.index,
        is_player: l.is_player,
        is_viewent: l.is_viewent,
        sequence: l.sequence,
        frame: l.frame,
        framerate: l.framerate,
        animtime: l.animtime,
        blending: l.blending,
        controller: l.controller,
        skin: l.skin,
        body: l.body,
        renderamt: l.renderamt,
        rendermode: l.rendermode,
        renderfx: l.renderfx,
        effects: l.effects,
        colormap: l.colormap,
        movetype: l.movetype,
        rendercolor: l.rendercolor,
        number: l.number,
        weaponmodel: l.weaponmodel,
        gaitsequence: l.gaitsequence,
        prevorigin: l.prevorigin,
        prevangles: l.prevangles,
        prevanimtime: l.prevanimtime,
        prevframe: l.prevframe,
        prevcontroller: l.prevcontroller,
        prevblending: l.prevblending,
        prevseqblending: l.prevseqblending,
        prevsequence: l.prevsequence,
        sequencetime: l.sequencetime,
        ..Default::default()
    }
}

fn synth_studio_entity(origin: [f32; 3], frame: f32) -> ClEntity {
    ClEntity {
        index: 7,
        number: 7,
        entity_type: ET_NORMAL,
        modelindex: 1,
        origin,
        angles: [0.0; 3],
        sequence: 0,
        frame,
        framerate: 1.0,
        animtime: 0.0,
        renderamt: 255,
        rendercolor: [255, 255, 255],
        scale: 1.0,
        ..Default::default()
    }
}

#[test]
fn studio_synth_entity_verts_offset_by_origin() {
    let header = stu::parse_studio_model(&synth_mdl()).expect("synth mdl parses");
    let mut game = ClGame::default();
    game.edict_upsert(synth_studio_entity([100.0, 200.0, 300.0], 0.0)).unwrap();

    let actives: Vec<ClEntity> = game.active_render_entities().iter().map(|e| (*e).clone()).collect();
    assert_eq!(actives.len(), 1);
    assert_eq!(actives[0].number, 7);

    let lite = actives[0].to_entity_lite();
    assert_eq!(lite.modelindex, 1);
    assert!(v_approx(&lite.origin, &[100.0, 200.0, 300.0]));

    let mut r = stu::StudioRenderer::default();
    let mut e = lite_to_entity_lite(&lite);
    let mut gl = stu::RecordingGl::new();
    let mut rng = stu::MinRandom;
    let polys = stu::draw_studio_entity(&mut r, &header, &mut e, &mut gl, 0.0, false, &mut rng);
    assert!(polys > 0, "polys {polys}");
    let verts: Vec<stu::Vec3> = gl.meshes.iter().flat_map(|m| m.verts.clone()).collect();
    assert_eq!(verts.len(), 3, "один треугольник = 3 вершины: {verts:?}");
    assert!(v_approx(&verts[0], &[100.0, 200.0, 300.0]), "v0 {:?}", verts[0]);
    assert!(v_approx(&verts[1], &[110.0, 200.0, 300.0]), "v1 {:?}", verts[1]);
    assert!(v_approx(&verts[2], &[100.0, 210.0, 300.0]), "v2 {:?}", verts[2]);
}

#[test]
fn studio_upsert_latches_prev_and_moves_verts() {
    let header = stu::parse_studio_model(&synth_mdl()).expect("synth mdl parses");
    let mut game = ClGame::default();
    game.edict_upsert(synth_studio_entity([100.0, 200.0, 300.0], 0.0)).unwrap();
    game.edict_upsert(synth_studio_entity([150.0, 200.0, 300.0], 0.0)).unwrap();

    let snap = game.edict_snapshot(7).unwrap();
    assert!(v_approx(&snap.origin, &[150.0, 200.0, 300.0]));
    assert!(v_approx(&snap.prevorigin, &[100.0, 200.0, 300.0]), "prevorigin {:?}", snap.prevorigin);

    let lite = snap.to_entity_lite();
    let mut r = stu::StudioRenderer::default();
    let mut e = lite_to_entity_lite(&lite);
    let mut gl = stu::RecordingGl::new();
    let mut rng = stu::MinRandom;
    let polys = stu::draw_studio_entity(&mut r, &header, &mut e, &mut gl, 0.0, false, &mut rng);
    assert!(polys > 0);
    let verts: Vec<stu::Vec3> = gl.meshes.iter().flat_map(|m| m.verts.clone()).collect();
    assert!(v_approx(&verts[0], &[150.0, 200.0, 300.0]), "v0 {:?}", verts[0]);
}

#[test]
fn sprite_synth_entity_quad_offset_by_origin() {
    let mut game = ClGame::default();
    let mut ent = synth_studio_entity([100.0, 50.0, 0.0], 0.0);
    ent.modelindex = 2;
    ent.frame = 0.0;
    game.edict_upsert(ent).unwrap();

    let snap = game.edict_snapshot(7).unwrap();
    let lite = snap.to_sprite_entity_state();
    assert_eq!(lite.modelindex, 2);
    assert!(v_approx(&lite.origin, &[100.0, 50.0, 0.0]));
    assert!(approx(lite.scale, 1.0));

    // настоящий SpriteEntityState из Lite-снапшота (1:1)
    let se = spr::SpriteEntityState {
        origin: lite.origin,
        angles: lite.angles,
        frame: lite.frame,
        framerate: lite.framerate,
        scale: lite.scale,
        renderamt: lite.renderamt,
        rendercolor: lite.rendercolor,
        rendermode: lite.rendermode,
        renderfx: lite.renderfx,
        effects: lite.effects,
        aiment: lite.aiment,
        movetype: lite.movetype,
        body: lite.body,
    };

    let frame = spr::SpriteFrame {
        width: 10,
        height: 10,
        up: 10.0,
        down: -10.0,
        left: -5.0,
        right: 5.0,
        gl_texturenum: 7,
    };
    let model = spr::SpriteModel {
        typ: spr::AngleType::FwdParallel,
        tex_format: spr::DrawType::Normal,
        maxwidth: 0,
        maxheight: 0,
        numframes: 1,
        radius: 0,
        facecull: spr::FaceType::CullFront,
        synctype: spr::SyncType::Sync,
        frames: vec![spr::FrameDesc::Single(frame)],
    };
    let mut handle = spr::SpriteModelHandle::new("s.spr", 0);
    handle.kind = spr::ModelKind::Sprite;
    handle.sprite = Some(model);

    let trace = |_: spr::Vec3, _: spr::Vec3| 1.0f32;
    let glow = spr::GlowContext {
        view_org: [0.0; 3],
        normal_pass: true,
        trace_fraction: &trace,
        flare_size: 200.0,
    };
    let w2s = |o: spr::Vec3| o;
    let cull = |_: spr::Vec3, _: spr::Vec3, _: spr::Vec3, _: f32| false;
    let occ = spr::OcclusionContext {
        mirror_view: false,
        viewport: [0.0, 0.0, 800.0, 600.0],
        world_to_screen: &w2s,
        glow: &glow,
        is_viewent: false,
        lefthand: 0,
        cull_model: &cull,
    };
    let light = |_: spr::Vec3, _: bool| [255u8, 255, 255];
    let view = spr::ViewBasis {
        forward: [1.0, 0.0, 0.0],
        right: [1.0, 0.0, 0.0],
        up: [0.0, 1.0, 0.0],
        org: [0.0; 3],
    };
    let ctx = spr::SpriteDrawContext {
        env_view: false,
        view,
        time: 0.0,
        cl_time: 0.0,
        view_yaw: 0.0,
        lerping_enabled: false,
        lighting_enabled: false,
        occlusion: &occ,
        light_for_point: &light,
        white_texture: -77,
        parent: None,
    };
    let mut latched = spr::LatchedState::default();
    let r = spr::draw_sprite_model(&se, &handle, &mut latched, &ctx).expect("sprite draws");
    assert_eq!(r.quads.len(), 1);
    // down/left угол: origin + down*up + left*right*scale(1)
    // = [100,-10,0]+0 + [-5,0,0] в осях view right=[1,0,0],up=[0,1,0]
    // → [100 + (-5)*1, 50 + (-10)*1, 0] = [95, 40, 0]
    assert!(v_approx(&r.quads[0].vertices[0].pos, &[95.0, 40.0, 0.0]), "v0 {:?}", r.quads[0].vertices[0].pos);
    // up/right угол: [105, 60, 0]
    assert!(v_approx(&r.quads[0].vertices[2].pos, &[105.0, 60.0, 0.0]), "v2 {:?}", r.quads[0].vertices[2].pos);

    // и через recording GL-эмиттер — команды Vertex3fv содержат те же точки
    let mut rec = spr::RealSpriteGl::recording();
    spr::emit_sprite_quads(&r, &mut rec);
    let verts: Vec<[f32; 3]> = rec
        .commands
        .iter()
        .filter_map(|c| match c {
            spr::SpriteGlCommand::Vertex3fv(v) => Some(*v),
            _ => None,
        })
        .collect();
    assert_eq!(verts.len(), 4);
    assert!(v_approx(&verts[0], &[95.0, 40.0, 0.0]), "rec v0 {verts:?}");
}

#[test]
fn entity_list_add_update_remove_and_filters() {
    let mut game = ClGame::default();
    // мир (index 0) — не в render-списке
    game.edict_upsert(ClEntity {
        index: 0,
        number: 0,
        modelindex: 1,
        ..Default::default()
    })
    .unwrap();
    // безмодельная — не активна
    game.edict_upsert(ClEntity {
        index: 3,
        number: 3,
        modelindex: 0,
        origin: [1.0, 2.0, 3.0],
        ..Default::default()
    })
    .unwrap();
    // живая студийная
    game.edict_upsert(synth_studio_entity([10.0, 0.0, 0.0], 0.0)).unwrap();
    // temp push (number<0 → append)
    let slot = game.edict_push(ClEntity {
        index: 0,
        number: -1,
        modelindex: 5,
        effects: 99,
        origin: [0.0, 5.0, 0.0],
        ..Default::default()
    });
    assert!(slot >= 8);
    // temp очистил effects (C CL_AddEntity index==0 → 0)
    assert_eq!(game.entities[slot].effects, 0);
    assert!(game.edict_is_alive(7));
    assert!(!game.edict_is_alive(3));

    let actives: Vec<i32> = game.active_render_entities().iter().map(|e| e.number).collect();
    assert_eq!(actives, vec![7], "только живая студийная; мир/модель-0/temp(index 0) отсечены: {actives:?}");

    // remove
    assert!(game.edict_remove(7));
    assert!(!game.edict_is_alive(7));
    assert!(game.active_render_entities().is_empty());
    assert!(game.edict_remove_slot(slot));
    // отрицательный number — отказ upsert
    assert!(game.edict_upsert(ClEntity { number: -1, ..Default::default() }).is_none());
}
