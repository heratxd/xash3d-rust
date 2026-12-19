use std::mem::{offset_of, size_of};
use std::os::raw::{c_char, c_float, c_int, c_long, c_void};
use w1_b028::*;

#[test]
fn interface_and_parm_consts() {
    assert_eq!(CL_RENDER_INTERFACE_VERSION, 35);
    assert_eq!(MAX_STUDIO_DECALS, 4096);
    let parms = [
        PARM_TEX_WIDTH, PARM_TEX_HEIGHT, PARM_TEX_SRC_WIDTH, PARM_TEX_SRC_HEIGHT,
        PARM_TEX_SKYBOX, PARM_TEX_SKYTEXNUM, PARM_TEX_LIGHTMAP, PARM_TEX_TARGET,
        PARM_TEX_TEXNUM, PARM_TEX_FLAGS, PARM_TEX_TYPE, PARM_TEX_CACHEFRAME,
        PARM_TEX_GLFORMAT, PARM_TEX_ENCODE, PARM_WORLD_VERSION, PARM_SKY_SPHERE,
        PARM_MAP_HAS_MIRRORS, PARM_MAP_HAS_DELUXE, PARM_MAX_ENTITIES,
        PARM_WIDESCREEN, PARM_FULLSCREEN, PARM_SCREEN_WIDTH, PARM_SCREEN_HEIGHT,
        PARM_CLIENT_INGAME, PARM_FEATURES, PARM_ACTIVE_TMU, PARM_CACHEFRAME,
        PARM_MAX_IMAGE_UNITS, PARM_CLIENT_ACTIVE, PARM_REBUILD_GAMMA,
    ];
    // 1..=14, пропуск зарезервированного 15, дальше 16..=31
    let expected: Vec<i32> = (1..=14).chain(16..=31).collect();
    assert_eq!(parms, expected.as_slice());
}

#[test]
fn skybox_and_tex_type() {
    assert_eq!(SKYBOX_RIGHT, 0);
    assert_eq!(SKYBOX_BACK, 1);
    assert_eq!(SKYBOX_LEFT, 2);
    assert_eq!(SKYBOX_FORWARD, 3);
    assert_eq!(SKYBOX_UP, 4);
    assert_eq!(SKYBOX_DOWN, 5);

    assert_eq!(texType_t::TEX_INVALID as i32, 0);
    assert_eq!(texType_t::TEX_SYSTEM as i32, 1);
    assert_eq!(texType_t::TEX_NOMIP as i32, 2);
    assert_eq!(texType_t::TEX_BRUSH as i32, 3);
    assert_eq!(texType_t::TEX_SPRITE as i32, 4);
    assert_eq!(texType_t::TEX_STUDIO as i32, 5);
    assert_eq!(texType_t::TEX_LIGHTMAP as i32, 6);
    assert_eq!(texType_t::TEX_DECAL as i32, 7);
    assert_eq!(texType_t::TEX_VGUI as i32, 8);
    assert_eq!(texType_t::TEX_CUBEMAP as i32, 9);
    assert_eq!(texType_t::TEX_DETAIL as i32, 10);
    assert_eq!(texType_t::TEX_REMAP as i32, 11);
    assert_eq!(texType_t::TEX_SCREENCOPY as i32, 12);
    assert_eq!(texType_t::TEX_CUSTOM as i32, 13);
    assert_eq!(texType_t::TEX_DEPTHMAP as i32, 14);
    assert_eq!(texType_t::default(), texType_t::TEX_INVALID);
    assert_eq!(size_of::<texType_t>(), size_of::<c_int>());
}

#[test]
fn tex_flags_bits_and_gap() {
    let bits: [texFlags_t; 28] = [
        TF_NEAREST, TF_KEEP_RGBDATA, TF_NOFLIP_TGA, TF_KEEP_8BIT, TF_NOPICMIP,
        TF_UNCOMPRESSED, TF_CUBEMAP, TF_DEPTHMAP, TF_INTENSITY, TF_LUMINANCE,
        TF_SKYSIDE, TF_CLAMP, TF_NOMIPMAP, TF_HAS_LUMA, TF_MAKELUMA, TF_NORMALMAP,
        TF_HAS_ALPHA, TF_FORCE_COLOR, TF_TEXTURE_1D, TF_BORDER, TF_TEXTURE_3D,
        TF_STATIC, TF_TEXTURE_RECTANGLE, TF_ALPHA_BORDER, TF_ALPHACONTRAST,
        TF_FLOAT, TF_NOCOMPARE, TF_FLOATDATA,
    ];
    let expected: Vec<texFlags_t> = (0..24).map(|i| 1 << i).chain([1 << 25, 1 << 26, 1 << 27, 1 << 28]).collect();
    assert_eq!(bits, expected.as_slice());
    // бит 24 в C пропущен — ни один флаг его не занимает, комбинации допустимы
    assert_eq!(TF_ALPHACONTRAST, 1 << 25);
    assert_eq!(TF_NEAREST | TF_CLAMP | TF_NOMIPMAP, (1 << 0) | (1 << 11) | (1 << 12));
    assert_eq!(size_of::<texFlags_t>(), size_of::<c_int>());
}

#[test]
fn dedup_base_types() {
    assert_eq!(size_of::<byte>(), 1);
    let v: vec3_t = [1.0, 2.0, 3.0];
    assert_eq!(v, [1.0f32, 2.0, 3.0]);
    assert_eq!(size_of::<vec3_t>(), 12);
    assert_eq!(FALSE as i32, 0);
    assert_eq!(TRUE as i32, 1);
    assert_eq!(qboolean::from(true), TRUE);
    assert!(bool::from(FALSE) == false);
    assert_eq!(size_of::<qboolean>(), size_of::<c_int>());
    assert_eq!(size_of::<color24>(), 3);
    assert_eq!(offset_of!(color24, g), 1);
}

#[test]
fn lightstyle_and_dlight_layout() {
    // lightstyle_t: 256 char + 256 float + int + float + qboolean + float = 1296
    assert_eq!(size_of::<lightstyle_t>(), 1296);
    assert_eq!(offset_of!(lightstyle_t, map), 256);
    assert_eq!(offset_of!(lightstyle_t, length), 1280);
    assert_eq!(offset_of!(lightstyle_t, value), 1284);
    assert_eq!(offset_of!(lightstyle_t, interp), 1288);
    assert_eq!(offset_of!(lightstyle_t, time), 1292);

    // dlight_t: vec3(12) + radius(4) + color24(3+pad1) + die/decay/minlight(12) + key(4) + dark(4) = 40
    assert_eq!(size_of::<dlight_t>(), 40);
    assert_eq!(offset_of!(dlight_t, radius), 12);
    assert_eq!(offset_of!(dlight_t, color), 16);
    assert_eq!(offset_of!(dlight_t, die), 20);
    assert_eq!(offset_of!(dlight_t, decay), 24);
    assert_eq!(offset_of!(dlight_t, minlight), 28);
    assert_eq!(offset_of!(dlight_t, key), 32);
    assert_eq!(offset_of!(dlight_t, dark), 36);
}

#[test]
fn modelstate_and_decallist_layout() {
    // C comment: "12 bytes here"
    assert_eq!(size_of::<modelstate_t>(), 12);
    assert_eq!(offset_of!(modelstate_t, sequence), 0);
    assert_eq!(offset_of!(modelstate_t, frame), 2);
    assert_eq!(offset_of!(modelstate_t, blending), 4);
    assert_eq!(offset_of!(modelstate_t, controller), 6);
    assert_eq!(offset_of!(modelstate_t, body), 10);
    assert_eq!(offset_of!(modelstate_t, skin), 11);

    assert_eq!(size_of::<decallist_t>(), 108);
    assert_eq!(offset_of!(decallist_t, position), 0);
    assert_eq!(offset_of!(decallist_t, name), 12);
    assert_eq!(offset_of!(decallist_t, entityIndex), 76);
    assert_eq!(offset_of!(decallist_t, depth), 78);
    assert_eq!(offset_of!(decallist_t, flags), 79);
    assert_eq!(offset_of!(decallist_t, scale), 80);
    assert_eq!(offset_of!(decallist_t, impactPlaneNormal), 84);
    assert_eq!(offset_of!(decallist_t, studio_state), 96);

    let mut d = decallist_t::default();
    d.position = [1.0, 2.0, 3.0];
    d.entityIndex = -5;
    d.studio_state.body = 7;
    assert_eq!(d.studio_state.skin, 0);
}

#[test]
fn opaque_stubs_are_zero_sized() {
    assert_eq!(size_of::<BEAM>(), 0);
    assert_eq!(size_of::<particle_t>(), 0);
    assert_eq!(size_of::<cl_entity_s>(), 0);
    assert_eq!(size_of::<model_s>(), 0);
    assert_eq!(size_of::<efrag_s>(), 0);
    assert_eq!(size_of::<decal_s>(), 0);
    assert_eq!(size_of::<msurface_s>(), 0);
    assert_eq!(size_of::<mstudiotex_s>(), 0);
    assert_eq!(size_of::<ref_overview_s>(), 0);
    assert_eq!(size_of::<ref_params_s>(), 0);
    // те же типы под tag- и typedef-именами
    let _b: BEAM = beam_s::default();
    let _p: particle_t = particle_s::default();
}

#[test]
fn render_api_layout_and_defaults() {
    let api = render_api_t::default();
    assert!(api.RenderGetParm.is_none());
    assert!(api.GetBeamChains.is_none());
    assert!(api.GL_LoadTexture.is_none());
    assert!(api.Host_Error.is_none());
    assert!(api.pfnGetFilesList.is_none());

    let ptr = size_of::<*const ()>();
    assert_eq!(offset_of!(render_api_s, RenderGetParm), 0);
    assert_eq!(offset_of!(render_api_s, GetBeamChains), 7 * ptr);
    assert_eq!(offset_of!(render_api_s, R_StoreEfrags), 11 * ptr);
    assert_eq!(offset_of!(render_api_s, GL_FreeTexture), 19 * ptr);
    assert_eq!(offset_of!(render_api_s, AVI_LoadVideo), 23 * ptr);
    assert_eq!(offset_of!(render_api_s, GL_Reserved3), 41 * ptr);
    assert_eq!(offset_of!(render_api_s, Host_Error), 45 * ptr);
    assert_eq!(offset_of!(render_api_s, pfnGetFilesList), 54 * ptr);
    // 55 function-pointer полей, каждое по одному указателю
    assert_eq!(size_of::<render_api_t>(), 55 * ptr);
    #[cfg(target_pointer_width = "64")]
    assert_eq!(size_of::<render_api_t>(), 440);

    // Option<fn> по размеру равен сырому указателю
    assert_eq!(size_of::<Option<unsafe extern "C" fn(c_int, c_int) -> c_int>>(), ptr);
}

#[test]
fn render_interface_layout() {
    let ri = render_interface_t::default();
    assert_eq!(ri.version, 0);
    assert!(ri.GL_RenderFrame.is_none());
    assert!(ri.Mod_ProcessUserData.is_none());

    let ptr = size_of::<*const ()>();
    assert_eq!(offset_of!(render_interface_s, version), 0);
    // после int идёт выравнивание до указателя
    assert_eq!(offset_of!(render_interface_s, GL_RenderFrame), ptr);
    assert_eq!(offset_of!(render_interface_s, GL_BuildLightmaps), 2 * ptr);
    assert_eq!(offset_of!(render_interface_s, R_SpeedsMessage), 7 * ptr);
    assert_eq!(offset_of!(render_interface_s, Mod_ProcessUserData), 9 * ptr);
    assert_eq!(size_of::<render_interface_t>(), 10 * ptr);
    #[cfg(target_pointer_width = "64")]
    assert_eq!(size_of::<render_interface_t>(), 80);
}

// ---- fake callbacks ----

unsafe extern "C" fn fake_get_parm(parm: c_int, arg: c_int) -> c_int {
    parm + arg
}
unsafe extern "C" fn fake_gamma(c: u8) -> u8 {
    c.saturating_mul(2)
}
// Host_Error — variadic extern "C" fn(*const c_char, ...): определять
// variadic-функции в стабильном Rust нельзя (feature c_variadic
// нестабильна), поэтому fake для него не пишется; тип поля и его
// offset/size проверены выше, вызов с аргументами — контракт вызывающего.
unsafe extern "C" fn fake_render_frame(_p: *const ref_params_s, draw: qboolean) -> c_int {
    if draw == TRUE { 1 } else { 0 }
}
unsafe extern "C" fn fake_alloc(size: usize, _f: *const c_char, _line: c_int) -> *mut c_void {
    size as *mut c_void
}
unsafe extern "C" fn fake_speeds(out: *mut c_char, size: usize) -> qboolean {
    if size > 0 && !out.is_null() {
        // SAFETY (test): out валиден на size байт по контракту вызывающего
        unsafe {
            *out = b'x' as c_char;
        }
    }
    TRUE
}
// сигнатуры остальных полей проверяются компиляцией назначений ниже
unsafe extern "C" fn fake_beam_chains(
    _a: *mut *mut *mut BEAM,
    _b: *mut *mut *mut BEAM,
    _c: *mut *mut *mut particle_t,
) {
}
unsafe extern "C" fn fake_files_list(
    _pat: *const c_char,
    _n: *mut c_int,
    _g: c_int,
) -> *mut *mut c_char {
    std::ptr::null_mut()
}
unsafe extern "C" fn fake_studio_tex(_e: *mut cl_entity_s) -> *mut mstudiotex_s {
    std::ptr::null_mut()
}
unsafe extern "C" fn fake_overview() -> *const ref_overview_s {
    std::ptr::null()
}
unsafe extern "C" fn fake_avi_info(
    _a: *mut c_void,
    _x: *mut c_long,
    _y: *mut c_long,
    _d: *mut c_float,
) -> c_int {
    0
}
unsafe extern "C" fn fake_create_tex(
    _n: *const c_char,
    _w: c_int,
    _h: c_int,
    _buf: *const c_void,
    _flags: c_int,
) -> c_int {
    -1
}

#[test]
fn calls_through_pointers() {
    let mut api = render_api_t::default();
    api.RenderGetParm = Some(fake_get_parm);
    api.TextureToTexGamma = Some(fake_gamma);
    api.GetBeamChains = Some(fake_beam_chains);
    api.pfnGetFilesList = Some(fake_files_list);
    api.StudioGetTexture = Some(fake_studio_tex);
    api.GetOverviewParms = Some(fake_overview);
    api.AVI_GetVideoInfo = Some(fake_avi_info);
    api.GL_CreateTexture = Some(fake_create_tex);
    api.pfnMemAlloc = Some(fake_alloc);

    // SAFETY: все используемые поля — Some(..) только что выше
    unsafe {
        assert_eq!((api.RenderGetParm.unwrap())(20, 22), 42);
        assert_eq!((api.TextureToTexGamma.unwrap())(21), 42);
        assert_eq!((api.TextureToTexGamma.unwrap())(200), 255); // saturating
        // Host_Error (variadic) через fake не вызывается — см. коммент у fake'ов
        let mut beams: *mut BEAM = std::ptr::null_mut();
        (api.GetBeamChains.unwrap())(
            &mut (&mut beams as *mut *mut BEAM) as *mut *mut *mut BEAM,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        assert_eq!((api.pfnMemAlloc.unwrap())(4096, std::ptr::null(), 7), 4096 as *mut c_void);
        assert!((api.StudioGetTexture.unwrap())(std::ptr::null_mut()).is_null());
        assert!((api.GetOverviewParms.unwrap())().is_null());
        assert!((api.pfnGetFilesList.unwrap())(std::ptr::null(), std::ptr::null_mut(), 0).is_null());
        assert_eq!((api.AVI_GetVideoInfo.unwrap())(
            std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()
        ), 0);
        assert_eq!((api.GL_CreateTexture.unwrap())(
            std::ptr::null(), 64, 64, std::ptr::null(), TF_NOMIPMAP
        ), -1);
    }

    // остальные поля остаются None (указатели не заполнены)
    assert!(api.GL_Bind.is_none());
    assert!(api.AVI_LoadVideo.is_none());
    assert!(api.pfnMemFree.is_none());
}

#[test]
fn interface_callbacks_call() {
    let mut ri = render_interface_t {
        version: CL_RENDER_INTERFACE_VERSION,
        GL_RenderFrame: Some(fake_render_frame),
        R_SpeedsMessage: Some(fake_speeds),
        ..Default::default()
    };
    assert_eq!(ri.version, 35);
    // SAFETY: поля GL_RenderFrame/R_SpeedsMessage — Some(..) выше;
    // buf жив и валиден на 16 байт.
    unsafe {
        assert_eq!((ri.GL_RenderFrame.unwrap())(std::ptr::null(), TRUE), 1);
        assert_eq!((ri.GL_RenderFrame.unwrap())(std::ptr::null(), FALSE), 0);
        let mut buf = [0u8; 16];
        assert_eq!(
            (ri.R_SpeedsMessage.unwrap())(buf.as_mut_ptr() as *mut c_char, 16),
            TRUE
        );
        assert_eq!(buf[0], b'x');
    }
    // частичная инициализация через ..Default: остальные поля None
    assert!(ri.GL_BuildLightmaps.is_none());
    assert!(ri.R_CreateStudioDecalList.is_none());
    ri.version = 0;
    assert_eq!(ri.version, 0);

    // типы остальных колбэков интерфейса компилируются назначениями
    let _check: Option<unsafe extern "C" fn()> = ri.GL_BuildLightmaps;
    let _check2: Option<unsafe extern "C" fn(*mut decallist_t, c_int, qboolean) -> c_int> =
        ri.R_CreateStudioDecalList;
    let _check3: Option<unsafe extern "C" fn(u32) -> *const c_char> = {
        let api = render_api_t::default();
        api.GL_TextureName
    };
}
