use std::mem::{offset_of, size_of};
use std::os::raw::{c_float, c_int, c_uchar};
use w1_b031::{
    model_s, triangleapi_s, triangleapi_t, TRICULLSTYLE, TRI_API_VERSION, TRI_FRONT,
    TRI_LINES, TRI_NONE, TRI_POINTS, TRI_POLYGON, TRI_QUADS, TRI_QUAD_STRIP,
    TRI_TRIANGLES, TRI_TRIANGLE_FAN, TRI_TRIANGLE_STRIP,
};

const PTR: usize = size_of::<*const ()>();

unsafe extern "C" fn fake_render_mode(_mode: c_int) {}
unsafe extern "C" fn fake_begin(_primitive: c_int) {}
unsafe extern "C" fn fake_end() {}
unsafe extern "C" fn fake_color4f(_r: c_float, _g: c_float, _b: c_float, _a: c_float) {}
unsafe extern "C" fn fake_color4ub(_r: c_uchar, _g: c_uchar, _b: c_uchar, _a: c_uchar) {}
unsafe extern "C" fn fake_tex_coord2f(_u: c_float, _v: c_float) {}
unsafe extern "C" fn fake_vertex3fv(p: *mut c_float) {
    // SAFETY: тесты передают валидный буфер из 3 float.
    unsafe {
        *p = *p.add(1);
        *p.add(1) = *p.add(1) + 10.0;
    }
}
unsafe extern "C" fn fake_vertex3f(_x: c_float, _y: c_float, _z: c_float) {}
unsafe extern "C" fn fake_brightness(_b: c_float) {}
unsafe extern "C" fn fake_cull_face(style: TRICULLSTYLE) -> c_int {
    style.as_c_int()
}
unsafe extern "C" fn fake_cull_face_void(style: TRICULLSTYLE) {
    let _ = style.as_c_int();
}
unsafe extern "C" fn fake_sprite_texture(_m: *mut model_s, frame: c_int) -> c_int {
    frame
}
unsafe extern "C" fn fake_world_to_screen(world: *mut c_float, screen: *mut c_float) -> c_int {
    // SAFETY: тесты передают валидные буферы из 3 float.
    unsafe {
        *screen = *world * 2.0;
        *screen.add(1) = *world.add(1) * 2.0;
        *screen.add(2) = *world.add(2) * 2.0;
    }
    1 // z clipped, как в C-комментарии
}
unsafe extern "C" fn fake_fog(_color: *mut c_float, _start: c_float, _end: c_float, _on: c_int) {}
unsafe extern "C" fn fake_screen_to_world(screen: *mut c_float, world: *mut c_float) {
    // SAFETY: тесты передают валидные буферы из 3 float.
    unsafe {
        *world = *screen / 2.0;
    }
}
unsafe extern "C" fn fake_get_matrix(_pname: c_int, matrix: *mut c_float) {
    // SAFETY: тесты передают валидный буфер из 16 float.
    unsafe {
        for i in 0..16 {
            *matrix.add(i) = i as c_float;
        }
    }
}
unsafe extern "C" fn fake_box_in_pvs(_mins: *mut c_float, _maxs: *mut c_float) -> c_int {
    42
}
unsafe extern "C" fn fake_light_at_point(_pos: *mut c_float, value: *mut c_float) {
    // SAFETY: тесты передают валидный буфер из 3 float.
    unsafe {
        *value = 0.5;
    }
}
unsafe extern "C" fn fake_color4f_rendermode(
    _r: c_float,
    _g: c_float,
    _b: c_float,
    _a: c_float,
    _rendermode: c_int,
) {
}
unsafe extern "C" fn fake_fog_params(_density: c_float, _skybox: c_int) {}

fn full_table() -> triangleapi_t {
    triangleapi_t {
        version: TRI_API_VERSION,
        RenderMode: Some(fake_render_mode),
        Begin: Some(fake_begin),
        End: Some(fake_end),
        Color4f: Some(fake_color4f),
        Color4ub: Some(fake_color4ub),
        TexCoord2f: Some(fake_tex_coord2f),
        Vertex3fv: Some(fake_vertex3fv),
        Vertex3f: Some(fake_vertex3f),
        Brightness: Some(fake_brightness),
        CullFace: Some(fake_cull_face_void),
        SpriteTexture: Some(fake_sprite_texture),
        WorldToScreen: Some(fake_world_to_screen),
        Fog: Some(fake_fog),
        ScreenToWorld: Some(fake_screen_to_world),
        GetMatrix: Some(fake_get_matrix),
        BoxInPVS: Some(fake_box_in_pvs),
        LightAtPoint: Some(fake_light_at_point),
        Color4fRendermode: Some(fake_color4f_rendermode),
        FogParams: Some(fake_fog_params),
    }
}

#[test]
fn constants_match_c() {
    assert_eq!(TRI_API_VERSION, 1);
    assert_eq!(TRI_TRIANGLES, 0);
    assert_eq!(TRI_TRIANGLE_FAN, 1);
    assert_eq!(TRI_QUADS, 2);
    assert_eq!(TRI_POLYGON, 3);
    assert_eq!(TRI_LINES, 4);
    assert_eq!(TRI_TRIANGLE_STRIP, 5);
    assert_eq!(TRI_QUAD_STRIP, 6);
    assert_eq!(TRI_POINTS, 7);
}

#[test]
fn cull_style_discriminants_and_conversion() {
    assert_eq!(TRICULLSTYLE::TRI_FRONT.as_c_int(), 0);
    assert_eq!(TRICULLSTYLE::TRI_NONE.as_c_int(), 1);
    assert_eq!(size_of::<TRICULLSTYLE>(), size_of::<c_int>());
    assert_eq!(TRI_FRONT, TRICULLSTYLE::TRI_FRONT);
    assert_eq!(TRI_NONE, TRICULLSTYLE::TRI_NONE);
    assert_eq!(TRICULLSTYLE::ALL.len(), 2);
    assert_eq!(TRICULLSTYLE::ALL[0], TRICULLSTYLE::TRI_FRONT);
    assert_eq!(TRICULLSTYLE::ALL[1], TRICULLSTYLE::TRI_NONE);
    assert_eq!(c_int::from(TRICULLSTYLE::TRI_FRONT), 0);
    assert_eq!(c_int::from(TRICULLSTYLE::TRI_NONE), 1);
    assert_eq!(TRICULLSTYLE::try_from(0), Ok(TRICULLSTYLE::TRI_FRONT));
    assert_eq!(TRICULLSTYLE::try_from(1), Ok(TRICULLSTYLE::TRI_NONE));
    assert_eq!(TRICULLSTYLE::try_from(2), Err(()));
    assert_eq!(TRICULLSTYLE::try_from(-1), Err(()));
    assert_eq!(TRICULLSTYLE::default(), TRICULLSTYLE::TRI_FRONT);
}

#[test]
fn layout_version_then_19_contiguous_fn_pointers() {
    assert_eq!(size_of::<Option<unsafe extern "C" fn()>>(), PTR);
    assert_eq!(offset_of!(triangleapi_t, version), 0);
    let first = offset_of!(triangleapi_t, RenderMode);
    assert_eq!(first, PTR.max(size_of::<c_int>())); // 8 on 64-bit, 4 on 32-bit
    // Поля идут подряд с шагом PTR, без пропусков в C-порядке.
    let offsets = [
        offset_of!(triangleapi_t, RenderMode),
        offset_of!(triangleapi_t, Begin),
        offset_of!(triangleapi_t, End),
        offset_of!(triangleapi_t, Color4f),
        offset_of!(triangleapi_t, Color4ub),
        offset_of!(triangleapi_t, TexCoord2f),
        offset_of!(triangleapi_t, Vertex3fv),
        offset_of!(triangleapi_t, Vertex3f),
        offset_of!(triangleapi_t, Brightness),
        offset_of!(triangleapi_t, CullFace),
        offset_of!(triangleapi_t, SpriteTexture),
        offset_of!(triangleapi_t, WorldToScreen),
        offset_of!(triangleapi_t, Fog),
        offset_of!(triangleapi_t, ScreenToWorld),
        offset_of!(triangleapi_t, GetMatrix),
        offset_of!(triangleapi_t, BoxInPVS),
        offset_of!(triangleapi_t, LightAtPoint),
        offset_of!(triangleapi_t, Color4fRendermode),
        offset_of!(triangleapi_t, FogParams),
    ];
    assert_eq!(offsets.len(), 19);
    for (i, &off) in offsets.iter().enumerate() {
        assert_eq!(off, first + i * PTR, "field #{i} offset");
    }
    let last_end = offsets[18] + PTR;
    let align = std::mem::align_of::<triangleapi_t>();
    assert_eq!(
        size_of::<triangleapi_t>(),
        last_end.div_ceil(align) * align
    );
    // 64-bit: 8 + 19*8 = 160; 32-bit: 4 + 19*4 = 80.
    assert_eq!(size_of::<triangleapi_t>(), first + 19 * PTR);
    // Tagname alias — тот же тип.
    assert_eq!(
        size_of::<triangleapi_s>(),
        size_of::<triangleapi_t>()
    );
}

#[test]
fn default_table_is_all_none() {
    let t = triangleapi_t::default();
    assert_eq!(t.version, 0);
    assert!(t.RenderMode.is_none());
    assert!(t.Begin.is_none());
    assert!(t.End.is_none());
    assert!(t.Color4f.is_none());
    assert!(t.Color4ub.is_none());
    assert!(t.TexCoord2f.is_none());
    assert!(t.Vertex3fv.is_none());
    assert!(t.Vertex3f.is_none());
    assert!(t.Brightness.is_none());
    assert!(t.CullFace.is_none());
    assert!(t.SpriteTexture.is_none());
    assert!(t.WorldToScreen.is_none());
    assert!(t.Fog.is_none());
    assert!(t.ScreenToWorld.is_none());
    assert!(t.GetMatrix.is_none());
    assert!(t.BoxInPVS.is_none());
    assert!(t.LightAtPoint.is_none());
    assert!(t.Color4fRendermode.is_none());
    assert!(t.FogParams.is_none());
}

#[test]
fn callbacks_can_be_installed_and_called() {
    // Часть фейков с возвратом проверяем отдельно от таблицы
    // (CullFace в C — void, fake_cull_face нужен только для проверки дискриминанта).
    assert_eq!(unsafe { fake_cull_face(TRICULLSTYLE::TRI_NONE) }, 1);

    let t = full_table();
    assert_eq!(t.version, TRI_API_VERSION);

    // SAFETY: все указатели ниже — валидные стеканые буферы нужного размера,
    // модель для SpriteTexture фейку игнорируется, null согласован с фейком.
    unsafe {
        t.RenderMode.unwrap()(1);
        t.Begin.unwrap()(TRI_TRIANGLES);
        t.End.unwrap()();
        t.Color4f.unwrap()(1.0, 0.0, 0.0, 1.0);
        t.Color4ub.unwrap()(255, 0, 0, 255);
        t.TexCoord2f.unwrap()(0.5, 0.25);
        t.Vertex3f.unwrap()(1.0, 2.0, 3.0);
        t.Brightness.unwrap()(0.75);
        t.CullFace.unwrap()(TRICULLSTYLE::TRI_FRONT);
        t.Color4fRendermode.unwrap()(1.0, 1.0, 1.0, 1.0, 2);
        t.FogParams.unwrap()(0.01, 1);

        let mut pnt = [1.0f32, 2.0, 3.0];
        t.Vertex3fv.unwrap()(pnt.as_mut_ptr());
        assert_eq!(pnt, [2.0, 12.0, 3.0]);

        let mut world = [1.0f32, 2.0, 3.0];
        let mut screen = [0.0f32; 3];
        let clipped = t.WorldToScreen.unwrap()(world.as_mut_ptr(), screen.as_mut_ptr());
        assert_eq!(clipped, 1);
        assert_eq!(screen, [2.0, 4.0, 6.0]);

        t.ScreenToWorld.unwrap()(screen.as_mut_ptr(), world.as_mut_ptr());
        assert_eq!(world[0], 1.0);

        let mut fog_color = [0.1f32, 0.2, 0.3];
        t.Fog.unwrap()(fog_color.as_mut_ptr(), 100.0, 1000.0, 1);

        let mut matrix = [0.0f32; 16];
        t.GetMatrix.unwrap()(123, matrix.as_mut_ptr());
        assert_eq!(matrix[15], 15.0);

        let mut mins = [0.0f32; 3];
        let mut maxs = [1.0f32; 3];
        assert_eq!(t.BoxInPVS.unwrap()(mins.as_mut_ptr(), maxs.as_mut_ptr()), 42);

        let mut pos = [0.0f32; 3];
        let mut value = [0.0f32; 3];
        t.LightAtPoint.unwrap()(pos.as_mut_ptr(), value.as_mut_ptr());
        assert_eq!(value[0], 0.5);

        assert_eq!(
            t.SpriteTexture.unwrap()(std::ptr::null_mut::<model_s>(), 7),
            7
        );
    }
}

#[test]
fn opaque_model_is_zero_sized() {
    assert_eq!(size_of::<model_s>(), 0);
    let m = model_s::default();
    assert_eq!(m, model_s { _private: [] });
}
