use std::collections::HashMap;
use w2_b023::*;

// ---------------------------------------------------------------------------
// Mock backend: records every GL/FS call the port makes.
// ---------------------------------------------------------------------------

struct MockBackend {
    names: HashMap<i32, String>,       // index -> gltexture name (with '#')
    by_name: HashMap<String, i32>,     // GL_FindTexture table
    next_index: i32,
    loaded: Vec<(String, usize, u32, [u8; 768])>, // name, raw size, flags, palette
    internal_calls: usize,
    internal_palettes: Vec<[u8; 768]>,
    internal_index: Option<i32>,
    load_image_ok: bool,
    freed: Vec<i32>,
    types: Vec<(i32, TexType)>,
}

impl MockBackend {
    fn new() -> Self {
        MockBackend {
            names: HashMap::new(),
            by_name: HashMap::new(),
            next_index: 100,
            loaded: Vec::new(),
            internal_calls: 0,
            internal_palettes: Vec::new(),
            internal_index: None,
            load_image_ok: true,
            freed: Vec::new(),
            types: Vec::new(),
        }
    }
    fn register(&mut self, index: i32, name: &str) {
        self.names.insert(index, name.to_string());
        self.by_name.insert(name.to_string(), index);
    }
}

impl RemapBackend for MockBackend {
    fn texture_name(&self, index: i32) -> Option<String> {
        self.names.get(&index).cloned()
    }
    fn find_texture(&self, name: &str) -> i32 {
        self.by_name.get(name).copied().unwrap_or(0)
    }
    fn load_texture(&mut self, name: &str, raw: &RawTexture, flags: u32) -> i32 {
        self.loaded.push((name.to_string(), raw.size(), flags, raw.palette));
        let index = self.next_index;
        self.next_index += 1;
        self.register(index, name);
        index
    }
    fn load_image_ok(&self, _name: &str, _raw: &RawTexture) -> bool {
        self.load_image_ok
    }
    fn load_texture_internal(&mut self, name: &str, raw: &RawTexture) -> i32 {
        self.internal_calls += 1;
        self.internal_palettes.push(raw.palette);
        self.internal_index
            .or_else(|| self.by_name.get(name).copied())
            .unwrap_or(0)
    }
    fn set_texture_type(&mut self, index: i32, ty: TexType) {
        self.types.push((index, ty));
    }
    fn free_texture(&mut self, index: i32) {
        self.freed.push(index);
    }
}

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

fn palette_with(entries: &[(usize, [u8; 3])]) -> [u8; 768] {
    let mut pal = [0u8; 768];
    for &(i, rgb) in entries {
        pal[i * 3..i * 3 + 3].copy_from_slice(&rgb);
    }
    pal
}

fn entry(pal: &[u8; 768], i: usize) -> [u8; 3] {
    [pal[i * 3], pal[i * 3 + 1], pal[i * 3 + 2]]
}

/// Source texture: top range = {5}, bottom range = {6} (anim_total),
/// entry 7 outside both, entry 0 black.
fn source_texture(gl_texturenum: i32) -> Texture {
    Texture::new(
        4,
        2,
        gl_texturenum,
        5,
        5,
        6,
        (0u8..8).collect(),
        palette_with(&[
            (5, [255, 0, 0]),
            (6, [255, 0, 0]),
            (7, [10, 20, 30]),
        ]),
    )
}

fn header_textures(cm_index: i32) -> Vec<MStudioTexture> {
    vec![
        MStudioTexture::new("body.bmp", 0, 8, 8, 10),
        MStudioTexture::new("dm_base.bmp", STUDIO_NF_COLORMAP, 4, 2, cm_index),
        MStudioTexture::new("legs.bmp", 0, 8, 8, 11),
    ]
}

fn studio_model(id: u32, cm_gl: i32) -> StudioModel {
    StudioModel {
        id,
        is_studio: true,
        name: "models/barney.mdl".to_string(),
        textures: vec![source_texture(cm_gl)],
    }
}

fn backend_with_cm(cm_gl: i32) -> MockBackend {
    let mut b = MockBackend::new();
    b.register(cm_gl, "#dm_base.bmp");
    b
}

// ---------------------------------------------------------------------------
// Constants / layouts (dedup values from the original headers)
// ---------------------------------------------------------------------------

#[test]
fn constants_match_c_headers() {
    assert_eq!(STUDIO_NF_COLORMAP, 0x0008);
    assert_eq!(TF_FORCE_COLOR, 1 << 17);
    assert_eq!(TexType::TexRemap as i32, 11);
    assert_eq!(TexType::TexStudio as i32, 5);
    assert_eq!(core::mem::size_of::<MStudioTexture>(), 80);
}

#[test]
fn mstudio_texture_name_roundtrip_and_truncation() {
    let t = MStudioTexture::new("dm_base.bmp", STUDIO_NF_COLORMAP, 4, 2, 20);
    assert_eq!(t.name_str(), "dm_base.bmp");
    assert!(t.is_colormap());
    let long = "x".repeat(100);
    let t = MStudioTexture::new(&long, 0, 1, 1, 0);
    assert_eq!(t.name_str().len(), 63); // Q_strncpy(..., 64)
}

// ---------------------------------------------------------------------------
// CL_CmpStudioTextures
// ---------------------------------------------------------------------------

#[test]
fn cmp_null_lists_are_unequal() {
    let a = header_textures(20);
    assert!(!cmp_studio_textures(2, None, Some(&a)));
    assert!(!cmp_studio_textures(2, Some(&a), None));
    assert!(!cmp_studio_textures(2, None, None));
}

#[test]
fn cmp_equal_lists_and_zero_count() {
    let a = header_textures(20);
    let b = header_textures(20);
    assert!(cmp_studio_textures(3, Some(&a), Some(&b)));
    assert!(cmp_studio_textures(0, Some(&a), Some(&b)));
}

#[test]
fn cmp_skips_colormap_indexes_in_p1() {
    let a = header_textures(20);
    let mut b = header_textures(99); // colormap copy got a new index
    assert!(cmp_studio_textures(3, Some(&a), Some(&b)));
    // asymmetry: the flag is checked on p1 only. With p1 plain at
    // this slot and p2 colormap, indexes are compared -> unequal.
    let mut a_plain = header_textures(20);
    a_plain[1].flags = 0;
    assert!(!cmp_studio_textures(3, Some(&a_plain), Some(&b)));
}

#[test]
fn cmp_plain_index_mismatch_and_short_list() {
    let a = header_textures(20);
    let mut b = header_textures(20);
    b[0].index = 42;
    assert!(!cmp_studio_textures(3, Some(&a), Some(&b)));
    assert!(!cmp_studio_textures(9, Some(&a), Some(&b)));
}

// ---------------------------------------------------------------------------
// Slot table: CL_GetRemapInfoForEntity index math
// ---------------------------------------------------------------------------

#[test]
fn slot_index_view_entity_uses_extra_slot() {
    let table = RemapTable::new(10);
    assert_eq!(table.slots.len(), 11); // maxRemapInfos = maxEntities + viewent
    assert_eq!(table.slot_index(&EntityRef::view()), Some(10));
    assert_eq!(table.slot_index(&EntityRef::normal(3)), Some(3));
    assert_eq!(table.slot_index(&EntityRef::normal(10)), Some(10));
}

#[test]
fn slot_index_out_of_range_is_none() {
    let table = RemapTable::new(10);
    assert_eq!(table.slot_index(&EntityRef::normal(11)), None);
    assert_eq!(table.slot_index(&EntityRef::normal(-1)), None);
}

#[test]
fn get_for_entity_null_and_view_lookup() {
    let mut table = RemapTable::new(10);
    assert!(table.get_for_entity(None).is_none()); // !e -> NULL
    assert!(table.get_for_entity(Some(&EntityRef::view())).is_none());
    table.slots[10] = Some(RemapInfo {
        textures: vec![],
        topcolor: 1,
        bottomcolor: 2,
        model_id: 7,
    });
    let info = table.get_for_entity(Some(&EntityRef::view())).unwrap();
    assert_eq!(info.model_id, 7);
    assert!(table.get_for_entity(Some(&EntityRef::normal(3))).is_none());
}

// ---------------------------------------------------------------------------
// Image_PaletteHueReplace (ported for CL_CreateRawTextureFromPixels)
// ---------------------------------------------------------------------------

#[test]
fn hue_replace_red_to_green_and_blue() {
    let mut pal = palette_with(&[(5, [255, 0, 0]), (6, [255, 0, 0]), (7, [10, 20, 30])]);
    palette_hue_replace(&mut pal, 85, 5, 5); // hue = 120 -> green
    assert_eq!(entry(&pal, 5), [0, 255, 0]);
    palette_hue_replace(&mut pal, 170, 6, 6); // hue = 240 -> blue
    assert_eq!(entry(&pal, 6), [0, 0, 255]);
    assert_eq!(entry(&pal, 7), [10, 20, 30]); // outside range untouched
}

#[test]
fn hue_replace_skips_black_and_keeps_grey() {
    let mut pal = palette_with(&[(0, [0, 0, 0]), (1, [128, 128, 128])]);
    palette_hue_replace(&mut pal, 85, 0, 1);
    assert_eq!(entry(&pal, 0), [0, 0, 0]); // maxcol == 0 -> continue
    assert_eq!(entry(&pal, 1), [128, 128, 128]); // sat = 0 -> unchanged
    palette_hue_replace(&mut pal, 85, 10, 5); // empty range: no-op, no panic
}

// ---------------------------------------------------------------------------
// CL_CreateRawTextureFromPixels
// ---------------------------------------------------------------------------

#[test]
fn raw_texture_header_size_and_ranges() {
    let tx = source_texture(20);
    assert_eq!(raw_texture_size(4, 2), 80 + 8 + 768);
    let raw = create_raw_texture_from_pixels(&tx, 85, 170);
    assert_eq!(raw.header.name_str(), "#raw_remap_image.mdl");
    assert_eq!(raw.header.flags, STUDIO_NF_COLORMAP);
    assert_eq!((raw.header.width, raw.header.height), (4, 2));
    assert_eq!(raw.header.index, 0); // pin.index never set in C
    assert_eq!(raw.size(), 80 + 8 + 768);
    assert_eq!(raw.to_bytes().len(), raw.size());
    assert_eq!(&raw.to_bytes()[64..68], &STUDIO_NF_COLORMAP.to_le_bytes());
    assert_eq!(raw.pixels, tx.pixels);
    // top [anim_min..anim_max] = {5}, bottom [anim_max+1..anim_total] = {6}
    assert_eq!(entry(&raw.palette, 5), [0, 255, 0]);
    assert_eq!(entry(&raw.palette, 6), [0, 0, 255]);
    assert_eq!(entry(&raw.palette, 7), [10, 20, 30]);
    // source untouched (C mutates + caller backs up; port works on a copy)
    assert_eq!(entry(&tx.palette, 5), [255, 0, 0]);
}

// ---------------------------------------------------------------------------
// CL_DuplicateTexture
// ---------------------------------------------------------------------------

#[test]
fn duplicate_texture_names_and_reindexes() {
    let model = studio_model(1, 20);
    let mut backend = backend_with_cm(20);
    let mut tex = MStudioTexture::new("dm_base.bmp", STUDIO_NF_COLORMAP, 4, 2, 20);
    duplicate_texture(&mut tex, &model, 3, 85, 170, &mut backend).unwrap();
    assert_eq!(tex.index, 100); // backend-issued copy index
    assert_eq!(backend.loaded.len(), 1);
    // C: "#%i_%s" % (entity number, glt->name + 1)  -- leading '#' skipped
    assert_eq!(backend.loaded[0].0, "#3_dm_base.bmp");
    assert_eq!(backend.loaded[0].2, TF_FORCE_COLOR);
    assert_eq!(backend.types, vec![(100, TexType::TexRemap)]);
    // hue-replaced copy reached the backend
    assert_eq!(entry(&backend.loaded[0].3, 5), [0, 255, 0]);
}

#[test]
fn duplicate_texture_missing_texture_is_error_not_abort() {
    let model = studio_model(1, 21); // gl_texturenum 21, not 20
    let mut backend = backend_with_cm(20);
    let mut tex = MStudioTexture::new("dm_base.bmp", STUDIO_NF_COLORMAP, 4, 2, 20);
    assert_eq!(
        duplicate_texture(&mut tex, &model, 3, 0, 0, &mut backend),
        Err(RemapError::TextureNotFound(20))
    );
}

// ---------------------------------------------------------------------------
// CL_AllocRemapInfo transitions
// ---------------------------------------------------------------------------

#[test]
fn alloc_creates_copy_and_duplicates_only_colormaps() {
    let model = studio_model(1, 20);
    let header = header_textures(20);
    let mut backend = backend_with_cm(20);
    let mut table = RemapTable::new(10);

    let out = alloc_remap_info(&mut table, 3, Some(&model), Some(&header), 3, 85, 170, &mut backend).unwrap();
    assert_eq!(out, AllocOutcome::Created);

    let info = table.get_slot(3).unwrap();
    assert_eq!(info.numtextures(), 3);
    assert_eq!((info.topcolor, info.bottomcolor), (85, 170));
    assert_eq!(info.model_id, 1);
    assert_eq!(info.textures[0].index, 10); // plain: untouched
    assert_eq!(info.textures[1].index, 100); // colormap: duplicated
    assert_eq!(info.textures[2].index, 11);
    assert_eq!(backend.loaded.len(), 1);
    assert_eq!(backend.loaded[0].0, "#3_dm_base.bmp");
}

#[test]
fn alloc_same_model_and_textures_is_unchanged() {
    let model = studio_model(1, 20);
    let header = header_textures(20);
    let mut backend = backend_with_cm(20);
    let mut table = RemapTable::new(10);
    alloc_remap_info(&mut table, 3, Some(&model), Some(&header), 3, 85, 170, &mut backend).unwrap();

    // second frame: header still lists the ORIGINAL colormap index,
    // stored copy has the duplicated one -> cmp skips it -> Unchanged
    let out = alloc_remap_info(&mut table, 3, Some(&model), Some(&header), 3, 0, 0, &mut backend).unwrap();
    assert_eq!(out, AllocOutcome::Unchanged);
    assert_eq!(backend.loaded.len(), 1); // no re-duplication
    assert!(backend.freed.is_empty());
    // colours NOT overwritten by alloc (update_remap_info's job)
    assert_eq!(table.get_slot(3).unwrap().topcolor, 85);
}

#[test]
fn alloc_new_model_id_recreates_and_frees_old() {
    let header = header_textures(20);
    let mut backend = backend_with_cm(20);
    let mut table = RemapTable::new(10);
    let m1 = studio_model(1, 20);
    alloc_remap_info(&mut table, 3, Some(&m1), Some(&header), 3, 85, 170, &mut backend).unwrap();

    let m2 = studio_model(2, 20); // barney -> gordon, same texture list
    let out = alloc_remap_info(&mut table, 3, Some(&m2), Some(&header), 3, 85, 170, &mut backend).unwrap();
    assert_eq!(out, AllocOutcome::Created);
    assert_eq!(backend.freed, vec![100]); // old colormap copy freed
    assert_eq!(backend.loaded.len(), 2);
    assert_eq!(table.get_slot(3).unwrap().textures[1].index, 101);
    assert_eq!(table.get_slot(3).unwrap().model_id, 2);
}

#[test]
fn alloc_changed_plain_index_recreates() {
    let model = studio_model(1, 20);
    let mut backend = backend_with_cm(20);
    let mut table = RemapTable::new(10);
    alloc_remap_info(&mut table, 3, Some(&model), Some(&header_textures(20)), 3, 85, 170, &mut backend).unwrap();

    let mut changed = header_textures(20);
    changed[0].index = 12; // plain texture changed -> cmp false
    let out = alloc_remap_info(&mut table, 3, Some(&model), Some(&changed), 3, 85, 170, &mut backend).unwrap();
    assert_eq!(out, AllocOutcome::Created);
    assert_eq!(backend.loaded.len(), 2);
}

#[test]
fn alloc_nonstudio_or_missing_model_frees_info() {
    let model = studio_model(1, 20);
    let header = header_textures(20);
    let mut backend = backend_with_cm(20);
    let mut table = RemapTable::new(10);
    alloc_remap_info(&mut table, 3, Some(&model), Some(&header), 3, 85, 170, &mut backend).unwrap();

    let mut brush = studio_model(9, 20);
    brush.is_studio = false;
    let out = alloc_remap_info(&mut table, 3, Some(&brush), Some(&header), 3, 85, 170, &mut backend).unwrap();
    assert_eq!(out, AllocOutcome::FreedNonStudio);
    assert!(table.get_slot(3).is_none());
    assert_eq!(backend.freed, vec![100]);

    // no model at all: same branch, nothing to free the second time
    let out = alloc_remap_info(&mut table, 3, None, Some(&header), 3, 85, 170, &mut backend).unwrap();
    assert_eq!(out, AllocOutcome::FreedNonStudio);
    assert_eq!(backend.freed.len(), 1);
}

#[test]
fn alloc_model_without_textures_frees_info() {
    let model = studio_model(1, 20);
    let mut backend = backend_with_cm(20);
    let mut table = RemapTable::new(10);
    alloc_remap_info(&mut table, 3, Some(&model), Some(&header_textures(20)), 3, 85, 170, &mut backend).unwrap();

    let out = alloc_remap_info(&mut table, 3, Some(&model), Some(&[]), 3, 85, 170, &mut backend).unwrap();
    assert_eq!(out, AllocOutcome::FreedNoTextures);
    assert!(table.get_slot(3).is_none());
    assert_eq!(backend.freed, vec![100]);
}

#[test]
fn alloc_missing_header_keeps_existing_info() {
    let model = studio_model(1, 20);
    let mut backend = backend_with_cm(20);
    let mut table = RemapTable::new(10);
    alloc_remap_info(&mut table, 3, Some(&model), Some(&header_textures(20)), 3, 85, 170, &mut backend).unwrap();

    let out = alloc_remap_info(&mut table, 3, Some(&model), None, 3, 85, 170, &mut backend).unwrap();
    assert_eq!(out, AllocOutcome::MissedHeader);
    assert!(table.get_slot(3).is_some()); // C returns without freeing
    assert!(backend.freed.is_empty());
}

// ---------------------------------------------------------------------------
// CL_UpdateTexture / CL_UpdateRemapInfo
// ---------------------------------------------------------------------------

#[test]
fn update_texture_not_found_by_mdl_name() {
    let model = studio_model(1, 42);
    let mut backend = MockBackend::new();
    backend.register(100, "#3_dm_base.bmp"); // copy exists, original name not registered
    let tex = MStudioTexture::new("dm_base.bmp", STUDIO_NF_COLORMAP, 4, 2, 100);
    let out = update_texture(&tex, &model, 85, 170, &mut backend).unwrap();
    assert_eq!(out, UpdateTextureOutcome::NotFound);
    assert_eq!(backend.internal_calls, 0);
}

#[test]
fn update_texture_reload_path_and_failures() {
    let model = studio_model(1, 42);
    let mut backend = MockBackend::new();
    backend.register(100, "#3_dm_base.bmp");
    backend.register(42, "#models/barney/dm_base.mdl");
    backend.internal_index = Some(100); // in-place reload keeps the slot
    let tex = MStudioTexture::new("dm_base.bmp", STUDIO_NF_COLORMAP, 4, 2, 100);

    let out = update_texture(&tex, &model, 85, 170, &mut backend).unwrap();
    assert_eq!(out, UpdateTextureOutcome::Updated);
    assert_eq!(backend.internal_calls, 1);
    assert_eq!(entry(&backend.internal_palettes[0], 5), [0, 255, 0]);

    backend.load_image_ok = false;
    assert_eq!(
        update_texture(&tex, &model, 85, 170, &mut backend),
        Err(RemapError::LoadImageFailed("#3_dm_base.bmp".to_string()))
    );

    backend.load_image_ok = true;
    backend.internal_index = Some(999);
    assert_eq!(
        update_texture(&tex, &model, 85, 170, &mut backend),
        Err(RemapError::IndexMismatch { expected: 100, got: 999 })
    );
}

#[test]
fn update_remap_info_colour_cache_transitions() {
    let model = studio_model(1, 20);
    let header = header_textures(20);
    let mut backend = backend_with_cm(20);
    let mut table = RemapTable::new(10);

    // no info yet
    assert_eq!(
        update_remap_info(&mut table, 3, &model, 1, 2, &mut backend).unwrap(),
        UpdateOutcome::NoInfo
    );

    alloc_remap_info(&mut table, 3, Some(&model), Some(&header), 3, 85, 170, &mut backend).unwrap();

    // same colours: valid, no re-upload
    assert_eq!(
        update_remap_info(&mut table, 3, &model, 85, 170, &mut backend).unwrap(),
        UpdateOutcome::Unchanged
    );
    assert_eq!(backend.internal_calls, 0);

    // new colours: original texture must resolve by mdl name
    backend.register(42, "#models/barney/dm_base.mdl");
    let mut model2 = model.clone();
    model2.textures[0].gl_texturenum = 42;
    backend.internal_index = Some(100); // duplicated copy index
    assert_eq!(
        update_remap_info(&mut table, 3, &model2, 0, 0, &mut backend).unwrap(),
        UpdateOutcome::Updated
    );
    assert_eq!(backend.internal_calls, 1);
    let info = table.get_slot(3).unwrap();
    assert_eq!((info.topcolor, info.bottomcolor), (0, 0));
}

// ---------------------------------------------------------------------------
// CL_FreeRemapInfo / CL_ClearAllRemaps
// ---------------------------------------------------------------------------

#[test]
fn free_remap_info_frees_only_colormap_copies() {
    let model = studio_model(1, 20);
    let mut backend = backend_with_cm(20);
    let mut table = RemapTable::new(10);
    alloc_remap_info(&mut table, 3, Some(&model), Some(&header_textures(20)), 3, 85, 170, &mut backend).unwrap();

    assert!(table.free_slot(3, &mut backend));
    assert_eq!(backend.freed, vec![100]); // plain indexes 10/11 NOT freed
    assert!(!table.free_slot(3, &mut backend)); // already gone
    assert_eq!(backend.freed.len(), 1);
}

#[test]
fn clear_all_remaps_frees_every_slot() {
    let model = studio_model(1, 20);
    let mut backend = backend_with_cm(20);
    let mut table = RemapTable::new(10);
    alloc_remap_info(&mut table, 3, Some(&model), Some(&header_textures(20)), 3, 85, 170, &mut backend).unwrap();
    alloc_remap_info(&mut table, 10, Some(&model), Some(&header_textures(20)), 0, 85, 170, &mut backend).unwrap();

    clear_all_remaps(&mut table, &mut backend);
    assert_eq!(backend.freed, vec![100, 101]);
    assert!(table.slots.iter().all(|s| s.is_none()));
}

// ---------------------------------------------------------------------------
// FS helpers (dedup, used for the update texture name)
// ---------------------------------------------------------------------------

#[test]
fn file_base_and_strip_extension() {
    assert_eq!(file_base("models/player/barney.bmp"), "barney");
    assert_eq!(file_base("barney"), "barney");
    assert_eq!(file_base("a.b/c"), "c");
    assert_eq!(file_base(""), "");
    assert_eq!(strip_extension("models/barney.mdl"), "models/barney");
    assert_eq!(strip_extension("models/barney"), "models/barney");
    assert_eq!(strip_extension("a.b/c"), "a.b/c");
    assert_eq!(strip_extension(""), "");
}
