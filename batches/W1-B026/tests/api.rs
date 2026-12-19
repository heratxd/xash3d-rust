use std::mem::{offset_of, size_of};
use std::os::raw::{c_char, c_double, c_float, c_int, c_void};
use std::ptr;
use w1_b026::*;

#[test]
fn version_constants() {
    assert_eq!(STUDIO_INTERFACE_VERSION, 1);
    assert_eq!(SV_BLENDING_INTERFACE_VERSION, 1);
}

#[test]
fn vec3_and_matrix_aliases() {
    assert_eq!(size_of::<Vec3>(), 12);
    let v: vec3_t = Vec3::new(1.0, 2.0, 3.0);
    assert_eq!((v.x, v.y, v.z), (1.0, 2.0, 3.0));
    // C: matrix3x4[3][4] == 12 floats flattened
    assert_eq!(size_of::<matrix3x4>(), 12 * size_of::<f32>());
    let m: matrix3x4 = [0.0; 12];
    assert_eq!(m.len(), 12);
    let _b: byte = 0u8;
    let _t: vec_t = 0.0f32;
}

#[test]
fn default_is_all_none() {
    let api = engine_studio_api_t::default();
    assert!(api.Mem_Calloc.is_none());
    assert!(api.Cache_Check.is_none());
    assert!(api.LoadCacheFile.is_none());
    assert!(api.Mod_ForName.is_none());
    assert!(api.Mod_Extradata.is_none());
    assert!(api.GetModelByIndex.is_none());
    assert!(api.GetCurrentEntity.is_none());
    assert!(api.PlayerInfo.is_none());
    assert!(api.GetPlayerState.is_none());
    assert!(api.GetViewEntity.is_none());
    assert!(api.GetTimes.is_none());
    assert!(api.GetCvar.is_none());
    assert!(api.GetViewInfo.is_none());
    assert!(api.GetChromeSprite.is_none());
    assert!(api.GetModelCounters.is_none());
    assert!(api.GetAliasScale.is_none());
    assert!(api.StudioGetBoneTransform.is_none());
    assert!(api.StudioGetLightTransform.is_none());
    assert!(api.StudioGetAliasTransform.is_none());
    assert!(api.StudioGetRotationMatrix.is_none());
    assert!(api.StudioSetupModel.is_none());
    assert!(api.StudioCheckBBox.is_none());
    assert!(api.StudioDynamicLight.is_none());
    assert!(api.StudioEntityLight.is_none());
    assert!(api.StudioSetupLighting.is_none());
    assert!(api.StudioDrawPoints.is_none());
    assert!(api.StudioDrawHulls.is_none());
    assert!(api.StudioDrawAbsBBox.is_none());
    assert!(api.StudioDrawBones.is_none());
    assert!(api.StudioSetupSkin.is_none());
    assert!(api.StudioSetRemapColors.is_none());
    assert!(api.SetupPlayerModel.is_none());
    assert!(api.StudioClientEvents.is_none());
    assert!(api.GetForceFaceFlags.is_none());
    assert!(api.SetForceFaceFlags.is_none());
    assert!(api.StudioSetHeader.is_none());
    assert!(api.SetRenderModel.is_none());
    assert!(api.SetupRenderer.is_none());
    assert!(api.RestoreRenderer.is_none());
    assert!(api.SetChromeOrigin.is_none());
    assert!(api.IsHardware.is_none());
    assert!(api.GL_StudioDrawShadow.is_none());
    assert!(api.GL_SetRenderMode.is_none());
    assert!(api.StudioSetRenderamt.is_none());
    assert!(api.StudioSetCullState.is_none());
    assert!(api.StudioRenderShadow.is_none());

    let srv = server_studio_api_t::default();
    assert!(srv.Mem_Calloc.is_none());
    assert!(srv.Cache_Check.is_none());
    assert!(srv.LoadCacheFile.is_none());
    assert!(srv.Mod_Extradata.is_none());

    let iface = r_studio_interface_t::default();
    assert_eq!(iface.version, 0);
    assert!(iface.StudioDrawModel.is_none());
    assert!(iface.StudioDrawPlayer.is_none());

    let sv = sv_blending_interface_t::default();
    assert_eq!(sv.version, 0);
    assert!(sv.SV_StudioSetupBones.is_none());
}

#[cfg(target_pointer_width = "64")]
#[test]
fn layout_64() {
    // engine: 46 fn pointers, no scalars/padding
    assert_eq!(size_of::<engine_studio_api_t>(), 46 * 8);
    assert_eq!(offset_of!(engine_studio_api_t, Mem_Calloc), 0);
    assert_eq!(offset_of!(engine_studio_api_t, GetAliasScale), 15 * 8);
    assert_eq!(offset_of!(engine_studio_api_t, StudioGetBoneTransform), 16 * 8);
    assert_eq!(offset_of!(engine_studio_api_t, StudioRenderShadow), 45 * 8);

    assert_eq!(size_of::<server_studio_api_t>(), 4 * 8);
    assert_eq!(offset_of!(server_studio_api_t, Mod_Extradata), 3 * 8);

    // version(4) + padding(4) + 2 pointers
    assert_eq!(size_of::<r_studio_interface_t>(), 24);
    assert_eq!(offset_of!(r_studio_interface_t, version), 0);
    assert_eq!(offset_of!(r_studio_interface_t, StudioDrawModel), 8);
    assert_eq!(offset_of!(r_studio_interface_t, StudioDrawPlayer), 16);

    assert_eq!(size_of::<sv_blending_interface_t>(), 16);
    assert_eq!(offset_of!(sv_blending_interface_t, version), 0);
    assert_eq!(offset_of!(sv_blending_interface_t, SV_StudioSetupBones), 8);
    assert_eq!(size_of::<Option<unsafe extern "C" fn()>>(), 8);
}

#[cfg(target_pointer_width = "32")]
#[test]
fn layout_32() {
    assert_eq!(size_of::<engine_studio_api_t>(), 46 * 4);
    assert_eq!(offset_of!(engine_studio_api_t, Mem_Calloc), 0);
    assert_eq!(offset_of!(engine_studio_api_t, StudioRenderShadow), 45 * 4);
    assert_eq!(size_of::<server_studio_api_t>(), 4 * 4);
    assert_eq!(size_of::<r_studio_interface_t>(), 4 + 2 * 4);
    assert_eq!(offset_of!(r_studio_interface_t, StudioDrawModel), 4);
    assert_eq!(offset_of!(r_studio_interface_t, StudioDrawPlayer), 8);
    assert_eq!(size_of::<sv_blending_interface_t>(), 4 + 4);
    assert_eq!(offset_of!(sv_blending_interface_t, SV_StudioSetupBones), 4);
}

unsafe extern "C" fn fake_calloc(number: c_int, size: usize) -> *mut c_void {
    if number > 0 && size > 0 {
        // Leak-free sentinel: tests never free via this fake; return a
        // stable non-null pointer so callers can check non-nullness.
        // SAFETY of callers: they only check the returned pointer.
        Box::leak(vec![0u8; (number as usize) * size].into_boxed_slice()).as_mut_ptr()
            as *mut c_void
    } else {
        ptr::null_mut()
    }
}

unsafe extern "C" fn fake_check_bbox() -> c_int {
    1
}

unsafe extern "C" fn fake_get_times(framecount: *mut c_int, current: *mut c_double, old: *mut c_double) {
    // SAFETY in test: all three pointers are to live locals below.
    unsafe {
        if !framecount.is_null() { *framecount = 7; }
        if !current.is_null() { *current = 1.5; }
        if !old.is_null() { *old = 0.5; }
    }
}

unsafe extern "C" fn fake_draw_model(flags: c_int) -> c_int {
    flags
}

unsafe extern "C" fn fake_draw_player(flags: c_int, _p: *mut entity_state_s) -> c_int {
    flags + 100
}

unsafe extern "C" fn fake_setup_bones(
    _model: *mut model_s,
    _frame: c_float,
    _sequence: c_int,
    angles: *const vec3_t,
    origin: *const vec3_t,
    _controller: *const byte,
    _blending: *const byte,
    i_bone: c_int,
    _edict: *const edict_t,
) {
    assert_eq!(i_bone, -1);
    // SAFETY in test: pointers point at live Vec3 locals below.
    unsafe {
        assert!(!angles.is_null() && !origin.is_null());
        assert_eq!((*angles).z, 30.0);
        assert_eq!((*origin).x, 4.0);
    }
}

#[test]
fn assign_and_call_callbacks() {
    let srv = server_studio_api_t {
        Mem_Calloc: Some(fake_calloc),
        ..Default::default()
    };
    // SAFETY: fake_calloc is a plain C-ABI fn; 2*8 bytes is allocated.
    let p = unsafe { srv.Mem_Calloc.expect("set above")(2, 8) };
    assert!(!p.is_null());

    let mut engine = engine_studio_api_t::default();
    engine.StudioCheckBBox = Some(fake_check_bbox);
    engine.GetTimes = Some(fake_get_times);
    // SAFETY: plain fn, no pointer args.
    assert_eq!(unsafe { engine.StudioCheckBBox.expect("set")() }, 1);

    let (mut fc, mut cur, mut old) = (0 as c_int, 0.0f64, 0.0f64);
    // SAFETY: pointers to live locals, fake only writes through them.
    unsafe {
        engine.GetTimes.expect("set")(&mut fc, &mut cur, &mut old);
    }
    assert_eq!((fc, cur, old), (7, 1.5, 0.5));

    let mut iface = r_studio_interface_t {
        version: STUDIO_INTERFACE_VERSION,
        StudioDrawModel: Some(fake_draw_model),
        StudioDrawPlayer: Some(fake_draw_player),
        ..Default::default()
    };
    assert_eq!(iface.version, 1);
    // SAFETY: player pointer is null, fake never derefs it.
    let draw = iface.StudioDrawPlayer.expect("set");
    assert_eq!(unsafe { draw(5, ptr::null_mut()) }, 105);
    // take() does not affect the other field
    let _ = iface.StudioDrawModel.take();
    assert!(iface.StudioDrawModel.is_none());

    let angles = Vec3::new(10.0, 20.0, 30.0);
    let origin = Vec3::new(4.0, 5.0, 6.0);
    let sv = sv_blending_interface_t {
        version: SV_BLENDING_INTERFACE_VERSION,
        SV_StudioSetupBones: Some(fake_setup_bones),
        ..Default::default()
    };
    assert_eq!(sv.version, 1);
    // SAFETY: all pointers point at live locals / statics for the call.
    unsafe {
        sv.SV_StudioSetupBones.expect("set")(
            ptr::null_mut(),
            0.5,
            2,
            &angles,
            &origin,
            ptr::null(),
            ptr::null(),
            -1,
            ptr::null(),
        );
    }
    let _name: *const c_char = ptr::null();
}

#[test]
fn opaque_stubs_are_pointer_sized_refs() {
    assert_eq!(size_of::<*mut cache_user_s>(), size_of::<usize>());
    assert_eq!(size_of::<*mut model_s>(), size_of::<usize>());
    assert_eq!(size_of::<*const cl_entity_s>(), size_of::<usize>());
    assert_eq!(size_of::<*mut player_info_s>(), size_of::<usize>());
    assert_eq!(size_of::<*mut entity_state_s>(), size_of::<usize>());
    assert_eq!(size_of::<*mut cvar_s>(), size_of::<usize>());
    assert_eq!(size_of::<*mut alight_s>(), size_of::<usize>());
    assert_eq!(size_of::<*const edict_t>(), size_of::<usize>());
    // _t aliases coincide with _s types
    let _a: model_t = model_s::default();
    let _b: cl_entity_t = cl_entity_t::default();
    let _c: entity_state_t = entity_state_t::default();
    let _d: player_info_t = player_info_t::default();
    let _e: cache_user_t = cache_user_t::default();
    let _f: cvar_t = cvar_t::default();
    let _g: alight_t = alight_t::default();
    let _h: edict_t = edict_t::default();
    // struct-tag aliases coincide with _t types
    let _s1: engine_studio_api_s = engine_studio_api_t::default();
    let _s2: server_studio_api_s = server_studio_api_t::default();
    let _s3: r_studio_interface_s = r_studio_interface_t::default();
    let _s4: sv_blending_interface_s = sv_blending_interface_t::default();
}
