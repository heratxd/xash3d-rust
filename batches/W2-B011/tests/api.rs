use std::mem::{align_of, offset_of, size_of};
use w2_b011::*;

#[test]
fn constants_match_c() {
    assert_eq!(STUDIO_VERSION, 10);
    assert_eq!(IDSTUDIOHEADER, 0x5453_4449);
    assert_eq!(IDSEQGRPHEADER, 0x5153_4449);
    assert_eq!(IDSTUDIOHEADER.to_le_bytes(), *b"IDST");
    assert_eq!(IDSEQGRPHEADER.to_le_bytes(), *b"IDSQ");

    assert_eq!(MAXSTUDIOTRIANGLES, 32768);
    assert_eq!(MAXSTUDIOVERTS, 4096);
    assert_eq!(MAXSTUDIOSEQUENCES, 256);
    assert_eq!(MAXSTUDIOSKINS, 256);
    assert_eq!(MAXSTUDIOSRCBONES, 512);
    assert_eq!(MAXSTUDIOBONES, 128);
    assert_eq!(MAXSTUDIOMODELS, 32);
    assert_eq!(MAXSTUDIOBODYPARTS, 32);
    assert_eq!(MAXSTUDIOGROUPS, 16);
    assert_eq!(MAXSTUDIOANIMATIONS, 512);
    assert_eq!(MAXSTUDIOMESHES, 256);
    assert_eq!(MAXSTUDIOEVENTS, 1024);
    assert_eq!(MAXSTUDIOPIVOTS, 256);
    assert_eq!(MAXSTUDIOBLENDS, 16);
    assert_eq!(MAXSTUDIOCONTROLLERS, 8);
    assert_eq!(MAXSTUDIOATTACHMENTS, 4);

    assert_eq!(STUDIO_ROCKET, 0x0001);
    assert_eq!(STUDIO_GRENADE, 0x0002);
    assert_eq!(STUDIO_GIB, 0x0004);
    assert_eq!(STUDIO_ROTATE, 0x0008);
    assert_eq!(STUDIO_TRACER, 0x0010);
    assert_eq!(STUDIO_ZOMGIB, 0x0020);
    assert_eq!(STUDIO_TRACER2, 0x0040);
    assert_eq!(STUDIO_TRACER3, 0x0080);
    assert_eq!(STUDIO_DYNAMIC_LIGHT, 0x0100);
    assert_eq!(STUDIO_TRACE_HITBOX, 0x0200);

    assert_eq!(STUDIO_NF_FLATSHADE, 0x0001);
    assert_eq!(STUDIO_NF_CHROME, 0x0002);
    assert_eq!(STUDIO_NF_FULLBRIGHT, 0x0004);
    assert_eq!(STUDIO_NF_COLORMAP, 0x0008);
    assert_eq!(STUDIO_NF_ALPHA, 0x0010);
    assert_eq!(STUDIO_NF_ADDITIVE, 0x0020);
    assert_eq!(STUDIO_NF_TRANSPARENT, 0x0040);
    assert_eq!(STUDIO_NF_NORMALMAP, 0x0080);
    assert_eq!(STUDIO_NF_GLOSSMAP, 0x0100);
    assert_eq!(STUDIO_NF_GLOSSPOWER, 0x0200);
    assert_eq!(STUDIO_NF_UV_COORDS, 1u32 << 31);

    assert_eq!(STUDIO_X, 0x0001);
    assert_eq!(STUDIO_Y, 0x0002);
    assert_eq!(STUDIO_Z, 0x0004);
    assert_eq!(STUDIO_XR, 0x0008);
    assert_eq!(STUDIO_YR, 0x0010);
    assert_eq!(STUDIO_ZR, 0x0020);
    assert_eq!(STUDIO_LX, 0x0040);
    assert_eq!(STUDIO_LY, 0x0080);
    assert_eq!(STUDIO_LZ, 0x0100);
    assert_eq!(STUDIO_AX, 0x0200);
    assert_eq!(STUDIO_AY, 0x0400);
    assert_eq!(STUDIO_AZ, 0x0800);
    assert_eq!(STUDIO_AXR, 0x1000);
    assert_eq!(STUDIO_AYR, 0x2000);
    assert_eq!(STUDIO_AZR, 0x4000);
    assert_eq!(STUDIO_TYPES, 0x7FFF);
    assert_eq!(STUDIO_TYPES, STUDIO_AZR | STUDIO_AYR | STUDIO_AXR | STUDIO_AZ | STUDIO_AY | STUDIO_AX | STUDIO_LZ | STUDIO_LY | STUDIO_LX | STUDIO_ZR | STUDIO_YR | STUDIO_XR | STUDIO_Z | STUDIO_Y | STUDIO_X);
    assert_eq!(STUDIO_RLOOP, 0x8000);

    assert_eq!(STUDIO_MOUTH, 4);
    assert_eq!(STUDIO_LOOPING, 0x0001);
    assert_eq!(STUDIO_STATIC, 0x8000);
    assert_eq!(STUDIO_HAS_NORMALS, 0x0001);
    assert_eq!(STUDIO_HAS_VERTICES, 0x0002);
    assert_eq!(STUDIO_HAS_BBOX, 0x0004);
    assert_eq!(STUDIO_HAS_CHROME, 0x0008);
}

#[test]
fn dep_type_sizes_match_c() {
    assert_eq!(size_of::<byte>(), 1);
    assert_eq!(size_of::<vec_t>(), 4);
    assert_eq!(size_of::<Vec3>(), 12);
    assert_eq!(align_of::<Vec3>(), 4);
    assert_eq!(size_of::<vec3_t>(), 12);
    assert_eq!(size_of::<matrix3x4>(), 48);
    assert_eq!(size_of::<cache_user_t>(), size_of::<*mut std::ffi::c_void>());
    assert_eq!(align_of::<cache_user_t>(), align_of::<*mut std::ffi::c_void>());
}

#[test]
fn sizes_match_c() {
    // Сверено с компилятором C по studio.h (x86_64 Linux).
    assert_eq!(size_of::<studiohdr_t>(), 244);
    assert_eq!(align_of::<studiohdr_t>(), 4);
    assert_eq!(size_of::<studioseqhdr_t>(), 76);
    assert_eq!(align_of::<studioseqhdr_t>(), 4);
    assert_eq!(size_of::<mstudiobone_t>(), 112);
    assert_eq!(align_of::<mstudiobone_t>(), 4);
    assert_eq!(size_of::<mstudiobonecontroller_t>(), 24);
    assert_eq!(size_of::<mstudiobbox_t>(), 32);
    // 104 байта на обеих платформах (см. conditional-поле `data`).
    assert_eq!(size_of::<mstudioseqgroup_t>(), 104);
    assert_eq!(
        align_of::<mstudioseqgroup_t>(),
        align_of::<*mut std::ffi::c_void>()
    );
    assert_eq!(size_of::<mstudioseqdesc_t>(), 176);
    assert_eq!(align_of::<mstudioseqdesc_t>(), 4);
    assert_eq!(size_of::<mstudioevent_t>(), 76);
    assert_eq!(size_of::<mstudiopivot_t>(), 20);
    assert_eq!(size_of::<mstudioattachment_t>(), 88);
    assert_eq!(size_of::<mstudioanim_t>(), 12);
    assert_eq!(align_of::<mstudioanim_t>(), 2);
    assert_eq!(size_of::<mstudioanimvalue_t>(), 2);
    assert_eq!(align_of::<mstudioanimvalue_t>(), 2);
    assert_eq!(size_of::<mstudioanimvalue_num_t>(), 2);
    assert_eq!(size_of::<mstudiobodyparts_t>(), 76);
    assert_eq!(size_of::<mstudiotexture_t>(), 80);
    assert_eq!(size_of::<mstudiomodel_t>(), 112);
    assert_eq!(size_of::<mstudiomesh_t>(), 20);
    assert_eq!(size_of::<mstudiotrivert_t>(), 8);
    assert_eq!(align_of::<mstudiotrivert_t>(), 2);
}

#[test]
fn offsets_match_c() {
    assert_eq!(offset_of!(studiohdr_t, ident), 0);
    assert_eq!(offset_of!(studiohdr_t, version), 4);
    assert_eq!(offset_of!(studiohdr_t, name), 8);
    assert_eq!(offset_of!(studiohdr_t, length), 72);
    assert_eq!(offset_of!(studiohdr_t, eyeposition), 76);
    assert_eq!(offset_of!(studiohdr_t, min), 88);
    assert_eq!(offset_of!(studiohdr_t, max), 100);
    assert_eq!(offset_of!(studiohdr_t, bbmin), 112);
    assert_eq!(offset_of!(studiohdr_t, bbmax), 124);
    assert_eq!(offset_of!(studiohdr_t, flags), 136);
    assert_eq!(offset_of!(studiohdr_t, numbones), 140);
    assert_eq!(offset_of!(studiohdr_t, boneindex), 144);
    assert_eq!(offset_of!(studiohdr_t, numbonecontrollers), 148);
    assert_eq!(offset_of!(studiohdr_t, numhitboxes), 156);
    assert_eq!(offset_of!(studiohdr_t, numseq), 164);
    assert_eq!(offset_of!(studiohdr_t, numseqgroups), 172);
    assert_eq!(offset_of!(studiohdr_t, texturedataindex), 188);
    assert_eq!(offset_of!(studiohdr_t, numskinref), 192);
    assert_eq!(offset_of!(studiohdr_t, numbodyparts), 204);
    assert_eq!(offset_of!(studiohdr_t, numattachments), 212);
    assert_eq!(offset_of!(studiohdr_t, soundtable), 220);
    assert_eq!(offset_of!(studiohdr_t, numtransitions), 236);
    assert_eq!(offset_of!(studiohdr_t, transitionindex), 240);

    assert_eq!(offset_of!(studioseqhdr_t, id), 0);
    assert_eq!(offset_of!(studioseqhdr_t, name), 8);
    assert_eq!(offset_of!(studioseqhdr_t, length), 72);

    assert_eq!(offset_of!(mstudiobone_t, name), 0);
    assert_eq!(offset_of!(mstudiobone_t, parent), 32);
    assert_eq!(offset_of!(mstudiobone_t, flags), 36);
    assert_eq!(offset_of!(mstudiobone_t, bonecontroller), 40);
    assert_eq!(offset_of!(mstudiobone_t, value), 64);
    assert_eq!(offset_of!(mstudiobone_t, scale), 88);

    assert_eq!(offset_of!(mstudiobonecontroller_t, bone), 0);
    assert_eq!(offset_of!(mstudiobonecontroller_t, r#type), 4);
    assert_eq!(offset_of!(mstudiobonecontroller_t, start), 8);
    assert_eq!(offset_of!(mstudiobonecontroller_t, end), 12);
    assert_eq!(offset_of!(mstudiobonecontroller_t, rest), 16);
    assert_eq!(offset_of!(mstudiobonecontroller_t, index), 20);

    assert_eq!(offset_of!(mstudiobbox_t, bone), 0);
    assert_eq!(offset_of!(mstudiobbox_t, group), 4);
    assert_eq!(offset_of!(mstudiobbox_t, bbmin), 8);
    assert_eq!(offset_of!(mstudiobbox_t, bbmax), 20);

    assert_eq!(offset_of!(mstudioseqgroup_t, label), 0);
    assert_eq!(offset_of!(mstudioseqgroup_t, name), 32);
    assert_eq!(offset_of!(mstudioseqgroup_t, cache), 96);
    #[cfg(target_pointer_width = "32")]
    assert_eq!(offset_of!(mstudioseqgroup_t, data), 100);

    assert_eq!(offset_of!(mstudioseqdesc_t, label), 0);
    assert_eq!(offset_of!(mstudioseqdesc_t, fps), 32);
    assert_eq!(offset_of!(mstudioseqdesc_t, flags), 36);
    assert_eq!(offset_of!(mstudioseqdesc_t, numevents), 48);
    assert_eq!(offset_of!(mstudioseqdesc_t, numframes), 56);
    assert_eq!(offset_of!(mstudioseqdesc_t, numpivots), 60);
    assert_eq!(offset_of!(mstudioseqdesc_t, motiontype), 68);
    assert_eq!(offset_of!(mstudioseqdesc_t, motionbone), 72);
    assert_eq!(offset_of!(mstudioseqdesc_t, linearmovement), 76);
    assert_eq!(offset_of!(mstudioseqdesc_t, automoveposindex), 88);
    assert_eq!(offset_of!(mstudioseqdesc_t, automoveangleindex), 92);
    assert_eq!(offset_of!(mstudioseqdesc_t, bbmin), 96);
    assert_eq!(offset_of!(mstudioseqdesc_t, bbmax), 108);
    assert_eq!(offset_of!(mstudioseqdesc_t, numblends), 120);
    assert_eq!(offset_of!(mstudioseqdesc_t, animindex), 124);
    assert_eq!(offset_of!(mstudioseqdesc_t, blendtype), 128);
    assert_eq!(offset_of!(mstudioseqdesc_t, blendstart), 136);
    assert_eq!(offset_of!(mstudioseqdesc_t, blendend), 144);
    assert_eq!(offset_of!(mstudioseqdesc_t, blendparent), 152);
    assert_eq!(offset_of!(mstudioseqdesc_t, seqgroup), 156);
    assert_eq!(offset_of!(mstudioseqdesc_t, entrynode), 160);
    assert_eq!(offset_of!(mstudioseqdesc_t, nextseq), 172);

    assert_eq!(offset_of!(mstudioevent_t, frame), 0);
    assert_eq!(offset_of!(mstudioevent_t, event), 4);
    assert_eq!(offset_of!(mstudioevent_t, r#type), 8);
    assert_eq!(offset_of!(mstudioevent_t, options), 12);

    assert_eq!(offset_of!(mstudiopivot_t, org), 0);
    assert_eq!(offset_of!(mstudiopivot_t, start), 12);
    assert_eq!(offset_of!(mstudiopivot_t, end), 16);

    assert_eq!(offset_of!(mstudioattachment_t, name), 0);
    assert_eq!(offset_of!(mstudioattachment_t, r#type), 32);
    assert_eq!(offset_of!(mstudioattachment_t, bone), 36);
    assert_eq!(offset_of!(mstudioattachment_t, org), 40);
    assert_eq!(offset_of!(mstudioattachment_t, vectors), 52);

    assert_eq!(offset_of!(mstudioanim_t, offset), 0);
    assert_eq!(offset_of!(mstudioanimvalue_num_t, valid), 0);
    assert_eq!(offset_of!(mstudioanimvalue_num_t, total), 1);

    assert_eq!(offset_of!(mstudiobodyparts_t, name), 0);
    assert_eq!(offset_of!(mstudiobodyparts_t, nummodels), 64);
    assert_eq!(offset_of!(mstudiobodyparts_t, base), 68);
    assert_eq!(offset_of!(mstudiobodyparts_t, modelindex), 72);

    assert_eq!(offset_of!(mstudiotexture_t, name), 0);
    assert_eq!(offset_of!(mstudiotexture_t, flags), 64);
    assert_eq!(offset_of!(mstudiotexture_t, width), 68);
    assert_eq!(offset_of!(mstudiotexture_t, height), 72);
    assert_eq!(offset_of!(mstudiotexture_t, index), 76);

    assert_eq!(offset_of!(mstudiomodel_t, name), 0);
    assert_eq!(offset_of!(mstudiomodel_t, r#type), 64);
    assert_eq!(offset_of!(mstudiomodel_t, boundingradius), 68);
    assert_eq!(offset_of!(mstudiomodel_t, nummesh), 72);
    assert_eq!(offset_of!(mstudiomodel_t, meshindex), 76);
    assert_eq!(offset_of!(mstudiomodel_t, numverts), 80);
    assert_eq!(offset_of!(mstudiomodel_t, numnorms), 92);
    assert_eq!(offset_of!(mstudiomodel_t, numgroups), 104);
    assert_eq!(offset_of!(mstudiomodel_t, groupindex), 108);

    assert_eq!(offset_of!(mstudiomesh_t, numtris), 0);
    assert_eq!(offset_of!(mstudiomesh_t, normindex), 16);

    assert_eq!(offset_of!(mstudiotrivert_t, vertindex), 0);
    assert_eq!(offset_of!(mstudiotrivert_t, normindex), 2);
    assert_eq!(offset_of!(mstudiotrivert_t, s), 4);
    assert_eq!(offset_of!(mstudiotrivert_t, t), 6);
}

#[test]
fn animvalue_union_aliases_same_bytes() {
    // little-endian x86: value == valid | total<<8
    let v = mstudioanimvalue_t { value: 0x0203 };
    assert_eq!(unsafe { v.num.valid }, 3);
    assert_eq!(unsafe { v.num.total }, 2);
    let n = mstudioanimvalue_t {
        num: mstudioanimvalue_num_t { valid: 7, total: 9 },
    };
    assert_eq!(unsafe { n.value }, 0x0907);
    assert_eq!(unsafe { mstudioanimvalue_t::default().value }, 0);
}

#[test]
fn default_and_mutation_smoke() {
    let mut h = studiohdr_t::default();
    assert_eq!(h.ident, 0);
    assert_eq!(h.version, 0);
    assert_eq!(h.eyeposition, Vec3::default());
    assert_eq!(h.transitionindex, 0);
    h.ident = IDSTUDIOHEADER;
    h.version = STUDIO_VERSION;
    h.name[0] = b'b' as i8;
    h.numbones = 3;
    h.eyeposition = Vec3::new(0.0, 0.0, 28.0);
    assert_eq!(h.name[0], b'b' as i8);
    assert_eq!(h.eyeposition.z, 28.0);

    let mut b = mstudiobone_t::default();
    b.parent = -1;
    b.bonecontroller[0] = STUDIO_X;
    b.value[0] = 1.5;
    assert_eq!(b.bonecontroller[0], STUDIO_X);
    assert_eq!(b.value[0], 1.5);

    let mut c = mstudiobonecontroller_t::default();
    c.r#type = STUDIO_MOUTH;
    c.index = STUDIO_MOUTH;
    assert_eq!(c.r#type, 4);
    assert_eq!(c.index, STUDIO_MOUTH);

    let mut d = mstudioseqdesc_t::default();
    d.fps = 30.0;
    d.flags = STUDIO_LOOPING;
    d.numframes = 42;
    d.blendtype[0] = STUDIO_YR;
    assert_eq!(d.flags, STUDIO_LOOPING);
    assert_eq!(d.numframes, 42);

    let mut t = mstudiotexture_t::default();
    t.flags = STUDIO_NF_CHROME | STUDIO_NF_UV_COORDS;
    t.width = 512;
    assert_eq!(t.flags & STUDIO_NF_CHROME, STUDIO_NF_CHROME);
    assert_eq!(t.width, 512);

    // C tag-алиасы — те же типы.
    let tex: mstudiotex_s = t;
    assert_eq!(tex.width, 512);
    let mut cu: cache_user_s = cache_user_t::default();
    assert!(cu.data.is_null());
    cu.data = std::ptr::null_mut();
    assert!(cu.data.is_null());

    let a: mstudioanim_t = mstudioanim_t { offset: [0, 1, 2, 3, 4, 5] };
    assert_eq!(a.offset[5], 5);
    let mut tri = mstudiotrivert_t::default();
    tri.vertindex = 12;
    tri.s = 100;
    assert_eq!(tri.vertindex, 12);
    assert_eq!(tri.s, 100);

    let mut g = mstudioseqgroup_t::default();
    g.label[0] = b'a' as i8;
    assert_eq!(g.label[0], b'a' as i8);
    assert!(g.cache.data.is_null());

    let mut e = mstudioevent_t::default();
    e.r#type = 1;
    e.options[0] = b'x' as i8;
    assert_eq!(e.r#type, 1);
}
