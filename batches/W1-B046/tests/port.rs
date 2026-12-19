use w1_b046::*;

// --- helpers ---------------------------------------------------------------

fn leaf() -> MNode {
    MNode {
        contents: CONTENTS_EMPTY,
        plane: MPlane::default(),
        children: [0, 0],
        firstsurface: 0,
        numsurfaces: 0,
    }
}

/// Surface with identity texinfo vecs (s = x, t = y), texture `name`.
fn surf(name: &str, texturemins: [i16; 2], extents: [i16; 2]) -> MSurface {
    MSurface {
        texturemins,
        extents,
        texinfo: Some(MTexInfo {
            vecs: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]],
            mipadjust: 0.0,
            texture: Some(Texture::from_name(name)),
            flags: 0,
        }),
    }
}

/// Single internal root (plane z = 0, children = leaves 1,2) with `surfaces`.
fn single_root_model(surfaces: Vec<MSurface>) -> Model {
    let n = surfaces.len() as u16;
    Model {
        typ: ModType::Brush,
        nodes: vec![
            MNode {
                contents: 0,
                plane: MPlane::axial(2, 0.0),
                children: [1, 2],
                firstsurface: 0,
                numsurfaces: n,
            },
            leaf(),
            leaf(),
        ],
        surfaces,
        hulls: vec![Hull::default()],
    }
}

fn pe(model: Model) -> PhysEnt {
    PhysEnt {
        origin: [0.0; 3],
        angles: [0.0; 3],
        model: Some(model),
    }
}

const DOWN: [f32; 3] = [16.0, 16.0, -10.0];
const UP: [f32; 3] = [16.0, 16.0, 10.0];

fn approx(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

// --- PM_RecursiveSurfCheck / PM_TraceSurface / PM_TraceTexture -------------

#[test]
fn crossing_hit_returns_surface_and_texture_name() {
    let ent = pe(single_root_model(vec![surf(
        "brickwall",
        [0, 0],
        [128, 128],
    )]));
    assert_eq!(PM_TraceSurface(&ent, DOWN, UP), Some(0));
    assert_eq!(PM_TraceTexture(&ent, DOWN, UP), Some("brickwall"));
}

#[test]
fn crossing_miss_outside_extents_returns_none() {
    let ent = pe(single_root_model(vec![surf(
        "brickwall",
        [0, 0],
        [128, 128],
    )]));
    let start = [200.0, 16.0, -10.0];
    let end = [200.0, 16.0, 10.0];
    assert_eq!(PM_TraceSurface(&ent, start, end), None);
    assert_eq!(PM_TraceTexture(&ent, start, end), None);
}

#[test]
fn first_matching_surface_wins() {
    // Surface 0 misses (s=16 > extents[0]=8); surface 1 hits.
    let ent = pe(single_root_model(vec![
        surf("firstmiss", [0, 0], [8, 64]),
        surf("metal1", [0, 0], [64, 64]),
    ]));
    assert_eq!(PM_TraceSurface(&ent, DOWN, UP), Some(1));
    assert_eq!(PM_TraceTexture(&ent, DOWN, UP), Some("metal1"));
}

#[test]
fn extents_boundary_is_inclusive() {
    let ent = pe(single_root_model(vec![surf("brickwall", [0, 0], [64, 64])]));
    // mid s == texturemins + extents -> hit (C uses <=).
    assert_eq!(
        PM_TraceSurface(&ent, [64.0, 16.0, -10.0], [64.0, 16.0, 10.0]),
        Some(0)
    );
    // s one texel past the extent -> miss.
    assert_eq!(
        PM_TraceSurface(&ent, [65.0, 16.0, -10.0], [65.0, 16.0, 10.0]),
        None
    );
}

#[test]
fn same_side_traces_descend_without_checking_surfaces() {
    let ent = pe(single_root_model(vec![surf(
        "brickwall",
        [0, 0],
        [128, 128],
    )]));
    // Both ends z >= 0: descends into children[0] (leaf) -> None.
    assert_eq!(
        PM_TraceSurface(&ent, [16.0, 16.0, 10.0], [16.0, 16.0, 20.0]),
        None
    );
    // Both ends z < 0: descends into children[1] (leaf) -> None.
    assert_eq!(
        PM_TraceSurface(&ent, [16.0, 16.0, -20.0], [16.0, 16.0, -10.0]),
        None
    );
}

#[test]
fn leaf_root_returns_none() {
    let model = single_root_model(vec![surf("brickwall", [0, 0], [128, 128])]);
    assert_eq!(PM_RecursiveSurfCheck(&model, 1, DOWN, UP), None);
    assert_eq!(PM_RecursiveSurfCheck(&model, 2, DOWN, UP), None);
}

#[test]
fn two_level_recursion_hits_deeper_surface() {
    // root: z=0 plane (no surfaces); node 1: x=48 plane with the surface.
    // Trace crosses root, recurses into children[^side], crosses node 1,
    // checks its surface at mid = (48, 16, 5).
    let model = Model {
        typ: ModType::Brush,
        nodes: vec![
            MNode {
                contents: 0,
                plane: MPlane::axial(2, 0.0),
                children: [1, 2],
                firstsurface: 0,
                numsurfaces: 0,
            },
            MNode {
                contents: 0,
                plane: MPlane::axial(0, 48.0),
                children: [3, 4],
                firstsurface: 0,
                numsurfaces: 1,
            },
            leaf(),
            leaf(),
            leaf(),
        ],
        surfaces: vec![surf("metal1", [0, 0], [128, 128])],
        hulls: vec![Hull::default()],
    };
    let start = [0.0, 16.0, -10.0];
    let end = [64.0, 16.0, 10.0];
    assert_eq!(PM_RecursiveSurfCheck(&model, 0, start, end), Some(0));
    let ent = pe(model);
    assert_eq!(PM_TraceTexture(&ent, start, end), Some("metal1"));
}

#[test]
fn generic_plane_type_ge_3_uses_dot_product() {
    let mut model = single_root_model(vec![surf("wood2", [0, 0], [128, 128])]);
    model.nodes[0].plane = MPlane {
        normal: [0.0, 0.0, 1.0],
        dist: 0.0,
        typ: 3,
        signbits: 0,
        pad: [0; 2],
    };
    assert_eq!(PM_RecursiveSurfCheck(&model, 0, DOWN, UP), Some(0));
    let ent = pe(model);
    assert_eq!(PM_TraceTexture(&ent, DOWN, UP), Some("wood2"));
}

#[test]
fn texcoord_cast_truncates_and_handles_negative() {
    // ds/dt are C (int) casts: 16.9 -> 16 (hits extents[0]=16 exactly).
    let ent = pe(single_root_model(vec![surf("floortile", [0, 0], [16, 64])]));
    assert_eq!(
        PM_TraceSurface(&ent, [16.9, 16.0, -10.0], [16.9, 16.0, 10.0]),
        Some(0)
    );
    // Negative mid x = -5.2 -> ds = -5 (toward zero); mins [-16,-64] hit.
    let ent = pe(single_root_model(vec![surf(
        "floortile",
        [-16, -64],
        [128, 128],
    )]));
    assert_eq!(
        PM_TraceSurface(&ent, [-5.2, 16.0, -10.0], [-5.2, 16.0, 10.0]),
        Some(0)
    );
}

#[test]
fn null_texinfo_skipped_null_texture_still_a_surface_hit() {
    // texinfo = NULL: C would crash; Rust port skips to the next surface.
    let no_texinfo = MSurface {
        texturemins: [0, 0],
        extents: [128, 128],
        texinfo: None,
    };
    let ent = pe(single_root_model(vec![
        no_texinfo,
        surf("brickwall", [0, 0], [128, 128]),
    ]));
    assert_eq!(PM_TraceSurface(&ent, DOWN, UP), Some(1));

    // texinfo present, texture = NULL: surface hit, but no texture name.
    let mut no_texture = surf("brickwall", [0, 0], [128, 128]);
    no_texture.texinfo.as_mut().unwrap().texture = None;
    let ent = pe(single_root_model(vec![no_texture]));
    assert_eq!(PM_TraceSurface(&ent, DOWN, UP), Some(0));
    assert_eq!(PM_TraceTexture(&ent, DOWN, UP), None);
}

#[test]
fn non_brush_and_missing_model_return_none() {
    let no_model = PhysEnt {
        origin: [0.0; 3],
        angles: [0.0; 3],
        model: None,
    };
    assert_eq!(PM_TraceSurface(&no_model, DOWN, UP), None);
    assert_eq!(PM_TraceTexture(&no_model, DOWN, UP), None);

    let mut sprite = single_root_model(vec![surf("brickwall", [0, 0], [128, 128])]);
    sprite.typ = ModType::Sprite;
    let ent = pe(sprite);
    assert_eq!(PM_TraceSurface(&ent, DOWN, UP), None);
    assert_eq!(PM_TraceTexture(&ent, DOWN, UP), None);
}

#[test]
fn origin_and_hull_clip_mins_offset_applied() {
    // offset = clip_mins + pe.origin = [10+100, 0, 0]; world x=126 -> local 16.
    let mut model = single_root_model(vec![surf("brickwall", [0, 0], [128, 128])]);
    model.hulls[0].clip_mins = [10.0, 0.0, 0.0];
    let mut ent = pe(model);
    ent.origin = [100.0, 0.0, 0.0];
    assert_eq!(
        PM_TraceTexture(&ent, [126.0, 16.0, -10.0], [126.0, 16.0, 10.0]),
        Some("brickwall")
    );
}

#[test]
fn firstclipnode_selects_start_node() {
    // Node 0 is a leaf (would return None); hull starts at node 1.
    let mut model = single_root_model(vec![surf("brickwall", [0, 0], [128, 128])]);
    let internal = model.nodes[0];
    model.nodes.insert(0, leaf());
    // shift children indices of the internal node by one
    model.nodes[1] = MNode {
        children: [internal.children[0] + 1, internal.children[1] + 1],
        ..internal
    };
    model.nodes[2] = leaf();
    model.nodes[3] = leaf();
    model.hulls[0].firstclipnode = 1;
    let ent = pe(model);
    assert_eq!(PM_TraceTexture(&ent, DOWN, UP), Some("brickwall"));
}

#[test]
fn yaw_angles_rotate_trace_into_model_frame() {
    let model = || single_root_model(vec![surf("brickwall", [0, 0], [64, 64])]);
    let flat = pe(model());
    assert_eq!(PM_TraceTexture(&flat, DOWN, UP), Some("brickwall"));

    // Yaw 90deg: local start/end become (16,-16,-+10); dt=-16 < texturemins
    // so the C rotation path (using world start/end, preserved quirk) misses.
    let mut rotated = pe(model());
    rotated.angles = [0.0, 90.0, 0.0];
    assert_eq!(PM_TraceTexture(&rotated, DOWN, UP), None);
}

// --- texture names ---------------------------------------------------------
// pm_surface.c has no name table; these are representative BSP/WAD texture
// names that must be passed through verbatim from texinfo->texture->name.

#[test]
fn texture_names_pass_through_verbatim() {
    for name in [
        "brickwall",
        "metal1",
        "wood2_8",
        "{water",
        "*sky",
        "floortile",
        "stone_4",
    ] {
        let ent = pe(single_root_model(vec![surf(name, [0, 0], [128, 128])]));
        assert_eq!(PM_TraceTexture(&ent, DOWN, UP), Some(name), "name={name}");
    }
}

#[test]
fn texture_name_field_nul_and_truncation() {
    assert_eq!(Texture::from_name("abc").name_str(), "abc");
    assert_eq!(
        Texture::from_name("0123456789abcdefg").name_str(),
        "0123456789abcdef"
    );
    let mut t = Texture::default();
    t.name = [b'a', b'b', 0, b'c', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    assert_eq!(t.name_str(), "ab");
    assert_eq!(Texture::default().name_str(), "");
}

// --- plane / matrix helpers ------------------------------------------------

#[test]
fn plane_diff_axial_and_generic() {
    assert!(approx(
        MPlane::axial(2, 5.0).plane_diff([1.0, 2.0, 9.0]),
        4.0
    ));
    let generic = MPlane {
        normal: [2.0, 0.0, 0.0],
        dist: 6.0,
        typ: 4,
        signbits: 0,
        pad: [0; 2],
    };
    assert!(approx(generic.plane_diff([5.0, 0.0, 0.0]), 4.0));
}

#[test]
fn matrix_create_from_entity_branches() {
    // identity branch (angles all zero), scale 1
    let m = Matrix4x4_CreateFromEntity([0.0; 3], [1.0, 2.0, 3.0], 1.0);
    assert!(approx(m[0][0], 1.0) && approx(m[1][1], 1.0) && approx(m[2][2], 1.0));
    assert!(approx(m[0][3], 1.0) && approx(m[1][3], 2.0) && approx(m[2][3], 3.0));
    assert!(approx(m[3][3], 1.0));

    // yaw-only branch, yaw = 90deg
    let m = Matrix4x4_CreateFromEntity([0.0, 90.0, 0.0], [0.0; 3], 1.0);
    assert!(approx(m[0][0], 0.0) && approx(m[0][1], -1.0));
    assert!(approx(m[1][0], 1.0) && approx(m[1][1], 0.0));
    assert!(approx(m[2][2], 1.0));

    // pitch-only branch, pitch = 90deg
    let m = Matrix4x4_CreateFromEntity([90.0, 0.0, 0.0], [0.0; 3], 1.0);
    assert!(approx(m[0][2], 1.0));
    assert!(approx(m[1][1], 1.0));
    assert!(approx(m[2][0], -1.0) && approx(m[2][2], 0.0));

    // roll branch (ROLL set takes priority), roll = 90deg, pitch = yaw = 0
    let m = Matrix4x4_CreateFromEntity([0.0, 0.0, 90.0], [0.0; 3], 1.0);
    assert!(approx(m[0][0], 1.0));
    assert!(approx(m[1][2], -1.0));
    assert!(approx(m[2][1], 1.0));
}

#[test]
fn vector_itransform_subtracts_origin_and_transposes() {
    // scale 2 + origin translation, no rotation: (v-origin)*2
    let m = Matrix4x4_CreateFromEntity([0.0; 3], [10.0, 20.0, 30.0], 2.0);
    let out = Matrix4x4_VectorITransform(&m, [12.0, 22.0, 32.0]);
    assert!(approx(out[0], 4.0) && approx(out[1], 4.0) && approx(out[2], 4.0));

    // yaw 90deg: (16,16,-10) -> (16,-16,-10)
    let m = Matrix4x4_CreateFromEntity([0.0, 90.0, 0.0], [0.0; 3], 1.0);
    let out = Matrix4x4_VectorITransform(&m, [16.0, 16.0, -10.0]);
    assert!(
        approx(out[0], 16.0) && approx(out[1], -16.0) && approx(out[2], -10.0),
        "out={out:?}"
    );
}
