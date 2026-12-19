//! WEAPONS/HUD: HudState roundtrip + synthetic viewent (is_viewent, origin 0)
//! → настоящий `w3_b023::draw_studio_entity` через `RecordingGl`, assert polys>0.
//! Реальный `v_ak47.mdl` — только если CS16_DIR задан и файл есть (как в W3-B023).

use w2_b018::*;
use w3_b023 as stu;

// ============ synthetic .mdl (тот же минимум, что entity_render.rs) ============

fn put_i32(b: &mut [u8], off: usize, v: i32) { b[off..off + 4].copy_from_slice(&v.to_le_bytes()); }
fn put_f32(b: &mut [u8], off: usize, v: f32) { put_i32(b, off, v.to_bits() as i32); }
fn put_str(b: &mut [u8], off: usize, s: &str) { b[off..off + s.len()].copy_from_slice(s.as_bytes()); }

fn synth_mdl() -> Vec<u8> {
    let mut b = vec![0u8; 244];
    let bone_off = b.len(); b.resize(b.len() + 112, 0);
    put_str(&mut b, bone_off, "root"); put_i32(&mut b, bone_off + 32, -1);
    for j in 0..6 { put_i32(&mut b, bone_off + 40 + 4 * j, -1); put_f32(&mut b, bone_off + 88 + 4 * j, 1.0); }
    let seq_off = b.len(); b.resize(b.len() + 176, 0);
    put_str(&mut b, seq_off, "idle"); put_f32(&mut b, seq_off + 32, 30.0);
    put_i32(&mut b, seq_off + 36, stu::STUDIO_LOOPING); put_i32(&mut b, seq_off + 56, 1);
    put_f32(&mut b, seq_off + 96, -10.0); put_f32(&mut b, seq_off + 100, -10.0);
    put_f32(&mut b, seq_off + 108, 10.0); put_f32(&mut b, seq_off + 112, 10.0);
    put_f32(&mut b, seq_off + 116, 20.0); put_i32(&mut b, seq_off + 120, 1);
    let anim_off = b.len(); put_i32(&mut b, seq_off + 124, anim_off as i32); b.resize(b.len() + 12, 0);
    let bp_off = b.len(); b.resize(b.len() + 76, 0);
    put_str(&mut b, bp_off, "bp"); put_i32(&mut b, bp_off + 64, 1); put_i32(&mut b, bp_off + 68, 1);
    let sub_off = b.len(); put_i32(&mut b, bp_off + 72, sub_off as i32); b.resize(b.len() + 112, 0);
    put_str(&mut b, sub_off, "sub"); put_f32(&mut b, sub_off + 68, 1.0);
    put_i32(&mut b, sub_off + 72, 1); put_i32(&mut b, sub_off + 80, 3); put_i32(&mut b, sub_off + 92, 3);
    let mesh_off = b.len(); put_i32(&mut b, sub_off + 76, mesh_off as i32); b.resize(b.len() + 20, 0);
    put_i32(&mut b, mesh_off, 1); put_i32(&mut b, mesh_off + 8, 0); put_i32(&mut b, mesh_off + 12, 3);
    let vert_off = b.len(); put_i32(&mut b, sub_off + 88, vert_off as i32);
    for v in [[0f32, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]] {
        for a in 0..3 { b.extend_from_slice(&v[a].to_le_bytes()); }
    }
    let vbone_off = b.len(); put_i32(&mut b, sub_off + 84, vbone_off as i32); b.extend_from_slice(&[0, 0, 0]);
    let norm_off = b.len(); put_i32(&mut b, sub_off + 100, norm_off as i32);
    for _ in 0..3 { for v in [0f32, 0.0, 1.0] { b.extend_from_slice(&v.to_le_bytes()); } }
    let nbone_off = b.len(); put_i32(&mut b, sub_off + 96, nbone_off as i32); b.extend_from_slice(&[0, 0, 0]);
    let tri_off = b.len(); put_i32(&mut b, mesh_off + 4, tri_off as i32);
    for s in [3i16, 0, 0, 0, 0, 1, 1, 10, 0, 2, 2, 0, 10, 0] { b.extend_from_slice(&s.to_le_bytes()); }
    let tex_off = b.len(); b.resize(b.len() + 80, 0);
    put_str(&mut b, tex_off, "tex.bmp"); put_i32(&mut b, tex_off + 68, 64);
    put_i32(&mut b, tex_off + 72, 64); put_i32(&mut b, tex_off + 76, 7);
    let skin_off = b.len(); b.extend_from_slice(&0i16.to_le_bytes());
    put_i32(&mut b, 0, stu::IDSTUDIOHEADER); put_i32(&mut b, 4, stu::STUDIO_VERSION);
    put_str(&mut b, 8, "synth.mdl"); let total = b.len() as i32; put_i32(&mut b, 72, total);
    let pairs: [(usize, i32, i32); 10] = [
        (0, 1, bone_off as i32), (2, 0, 0), (4, 0, 0), (6, 1, seq_off as i32), (8, 1, 0),
        (10, 1, tex_off as i32), (16, 1, bp_off as i32), (18, 0, 0), (20, 0, 0), (24, 0, 0),
    ];
    for (i, n, o) in pairs { put_i32(&mut b, 140 + 4 * i, n); put_i32(&mut b, 140 + 4 * (i + 1), o); }
    put_i32(&mut b, 140 + 4 * 12, tex_off as i32 + 80); put_i32(&mut b, 140 + 4 * 13, 1);
    put_i32(&mut b, 140 + 4 * 14, 1); put_i32(&mut b, 140 + 4 * 15, skin_off as i32);
    b
}

fn approx(a: f32, b: f32) -> bool { (a - b).abs() < 1e-4 }
fn v_approx(a: &[f32; 3], b: &[f32; 3]) -> bool { approx(a[0], b[0]) && approx(a[1], b[1]) && approx(a[2], b[2]) }

// ============ HudState roundtrip ============

#[test]
fn hud_state_roundtrip_health_armor_ammo_weapon() {
    let mut g = ClGame::default();
    // дефолт CS: полный HP, без брони/патронов
    assert_eq!(g.hud_state().health, 100);
    assert_eq!(g.hud_state().armor, 0);
    assert!(!g.hud_state().has_armor());

    g.set_hud_health(74);
    g.set_hud_armor(50);
    g.set_hud_ammo(30, 90, 0);
    g.set_hud_weapon("ak47", 42, 3);

    let h = g.hud_state();
    assert_eq!(h.health, 74);
    assert_eq!(h.armor, 50);
    assert!(h.has_armor());
    assert_eq!(h.ammo_primary, 30);
    assert_eq!(h.ammo_reserve, 90);
    assert_eq!(h.ammo_secondary, 0);
    assert_eq!(h.weapon_name, "ak47");
    assert_eq!(h.viewmodel_index, 42);
    assert_eq!(h.viewmodel_path, "models/v_ak47.mdl");
    assert_eq!(h.weaponseq, 3);
    assert!(h.has_weapon() && !h.is_dead());
}

#[test]
fn hud_state_dead_gate_matches_c_refdef_health() {
    let mut g = ClGame::default();
    g.set_hud_health(0);
    assert!(g.hud_state().is_dead());
    assert!(g.hud_is_dead());
    assert!(!g.hud_state().has_weapon());
    // R_DrawViewModel гейт: health<=0 → не рисовать, даже с моделью
    g.refdef_viewentity = g.playernum + 1;
    assert!(!g.viewmodel_visible(true, true));
    g.set_hud_health(100);
    assert!(g.viewmodel_visible(true, true));
    // thirdperson тоже режет (C дословно)
    g.thirdperson = true;
    assert!(!g.viewmodel_visible(true, true));
}

// ============ viewmodel-путь по имени оружия ============

#[test]
fn viewmodel_path_from_weapon_name() {
    assert_eq!(default_viewmodel_path("ak47"), "models/v_ak47.mdl");
    assert_eq!(default_viewmodel_path("weapon_ak47"), "models/v_ak47.mdl");
    assert_eq!(default_viewmodel_path("v_awp.mdl"), "models/v_awp.mdl");
    assert_eq!(default_viewmodel_path("models/v_knife.mdl"), "models/v_knife.mdl");
    assert_eq!(default_viewmodel_path(""), "");
    assert_eq!(viewmodel_path("deagle"), "models/v_deagle.mdl");
}

// ============ synthetic viewent → draw_studio_entity (origin 0) ============

#[test]
fn synthetic_viewent_draws_at_origin_zero_polys_gt_zero() {
    let header = stu::parse_studio_model(&synth_mdl()).expect("synth mdl parses");
    let mut game = ClGame::default();
    game.refdef_viewentity = game.playernum + 1;
    game.set_hud_weapon("ak47", 7, 0);

    let ce = game.setup_viewent_frame([0.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
    assert!(ce.is_viewent);
    assert_eq!(ce.origin, [0.0, 0.0, 0.0]);
    assert_eq!(ce.modelindex, 7);

    assert!(game.viewmodel_visible(true, true), "гейты R_DrawViewModel открыты");

    let mut e = ClGame::viewent_to_entity_lite(&ce);
    assert!(e.is_viewent);
    assert_eq!(e.origin, [0.0, 0.0, 0.0]);

    let mut r = stu::StudioRenderer::default();
    let mut gl = stu::RecordingGl::new();
    let mut rng = stu::MinRandom;
    let polys = stu::draw_studio_entity(&mut r, &header, &mut e, &mut gl, 0.0, false, &mut rng);
    assert!(polys > 0, "polys {polys}");
    let verts: Vec<stu::Vec3> = gl.meshes.iter().flat_map(|m| m.verts.clone()).collect();
    assert_eq!(verts.len(), 3);
    assert!(v_approx(&verts[0], &[0.0, 0.0, 0.0]), "v0 {:?}", verts[0]);
    assert!(v_approx(&verts[1], &[10.0, 0.0, 0.0]), "v1 {:?}", verts[1]);
    assert!(v_approx(&verts[2], &[0.0, 10.0, 0.0]), "v2 {:?}", verts[2]);
}

// ============ реальный v_ak47.mdl (только если CS16_DIR задан) ============

#[test]
fn real_cs_v_ak47_loads_and_draws_as_viewent() {
    let dir = std::env::var("CS16_DIR").unwrap_or_default();
    let path = format!("{dir}/cstrike/models/v_ak47.mdl");
    if dir.is_empty() || !std::path::Path::new(&path).exists() {
        return; // на этой машине путь иной — синтетика выше покрывает маршрут
    }
    let loaded = load_viewmodel_file(&path).expect("real v_ak47.mdl parses");
    assert_eq!(loaded.path, path);
    assert!(!loaded.header.bodyparts.is_empty());
    assert!(!loaded.header.seqs.is_empty(), "seqs: {}", loaded.header.seqs.len());

    let mut game = ClGame::default();
    game.refdef_viewentity = game.playernum + 1;
    game.set_hud_weapon("ak47", 7, 0);
    let ce = game.setup_viewent_frame([0.0; 3], [0.0; 3]);
    let mut e = ClGame::viewent_to_entity_lite(&ce);
    let mut r = stu::StudioRenderer::default();
    let mut gl = stu::RecordingGl::new();
    let mut rng = stu::MinRandom;
    let polys = stu::draw_studio_entity(&mut r, &loaded.header, &mut e, &mut gl, 0.0, false, &mut rng);
    assert!(polys > 0, "real v_ak47 polys {polys}");
}

// ============ загрузка через EngineHost VFS ============

struct VfsHost;
impl EngineHost for VfsHost {
    fn fs_load_file(&mut self, name: &str) -> Option<Vec<u8>> {
        if name == "models/v_ak47.mdl" { Some(synth_mdl()) } else { None }
    }
}

#[test]
fn load_viewmodel_via_host_vfs() {
    let mut host = VfsHost;
    let loaded = load_viewmodel_from_host(&mut host, "models/v_ak47.mdl").expect("vfs load");
    assert_eq!(loaded.path, "models/v_ak47.mdl");
    assert_eq!(loaded.header.bones.len(), 1);
    assert_eq!(loaded.header.seqs.len(), 1);

    let mut host = VfsHost;
    let err = load_viewmodel_from_host(&mut host, "models/v_nope.mdl").unwrap_err();
    assert_eq!(err.path, "models/v_nope.mdl");
    assert!(err.message.contains("not found"), "{}", err.message);
}
