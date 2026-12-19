use w3_b016::*;

fn approx(a: f32, b: f32, eps: f32) -> bool {
    (a - b).abs() <= eps
}

fn approx_mat(a: &Matrix4x4, b: &Matrix4x4, eps: f32) -> bool {
    a.iter()
        .zip(b.iter())
        .all(|(ra, rb)| ra.iter().zip(rb.iter()).all(|(x, y)| approx(*x, *y, eps)))
}

#[test]
fn vec3_struct_and_alias() {
    let v: vec3_t = Vec3::new(1.0, 2.0, 3.0);
    assert_eq!(v.x, 1.0);
    assert_eq!(v[1], 2.0);
    assert_eq!(v.to_array(), [1.0, 2.0, 3.0]);
    let mut w = Vec3::from_array([4.0, 5.0, 6.0]);
    w[2] = 7.0;
    assert_eq!(w.z, 7.0);
}

#[test]
fn deg_rad_roundtrip_and_constants() {
    assert!(approx(deg2rad(180.0), M_PI, 1e-6));
    assert!(approx(rad2deg(M_PI), 180.0, 1e-4));
    assert!(approx(rad2deg(deg2rad(37.0)), 37.0, 1e-4));
    assert!(approx(M_PI2, 2.0 * M_PI, 1e-6));
    let (s, c) = sin_cos(0.0);
    assert_eq!(s, 0.0);
    assert_eq!(c, 1.0);
}

#[test]
fn calc_fov_square_is_90() {
    let mut fov_x = 90.0f32;
    let fov_y = v_calc_fov(&mut fov_x, 100.0, 100.0);
    assert!(approx(fov_y, 90.0, 1e-4), "fov_y={fov_y}");
    assert_eq!(fov_x, 90.0);
}

#[test]
fn calc_fov_narrower_height_gives_smaller_y() {
    let mut fov_x = 90.0f32;
    let wide = v_calc_fov(&mut fov_x, 640.0, 480.0);
    let mut fov_x2 = 90.0f32;
    let square = v_calc_fov(&mut fov_x2, 480.0, 480.0);
    assert!(wide < square);
    assert!(wide > 0.0);
}

#[test]
fn calc_fov_bad_values_clamped_to_90() {
    for bad in [0.0f32, -5.0, 0.5, 171.0, 360.0] {
        let mut fov_x = bad;
        let fov_y = v_calc_fov(&mut fov_x, 100.0, 100.0);
        assert_eq!(fov_x, 90.0, "bad={bad}");
        assert!(approx(fov_y, 90.0, 1e-4), "bad={bad} fov_y={fov_y}");
    }
}

#[test]
fn calc_fov_boundary_values_kept() {
    for ok in [1.0f32, 170.0] {
        let mut fov_x = ok;
        let _ = v_calc_fov(&mut fov_x, 640.0, 480.0);
        assert_eq!(fov_x, ok);
    }
}

#[test]
fn calc_fov_logged_reports_only_when_not_demo() {
    let mut logs: Vec<String> = Vec::new();
    let mut fov_x = 200.0f32;
    let _ = v_calc_fov_logged(&mut fov_x, 100.0, 100.0, false, &mut logs);
    assert_eq!(fov_x, 90.0);
    assert_eq!(logs.len(), 1);
    assert!(logs[0].contains("bad fov 200"), "log={}", logs[0]);

    let mut logs2: Vec<String> = Vec::new();
    let mut fov_x = 200.0f32;
    let _ = v_calc_fov_logged(&mut fov_x, 100.0, 100.0, true, &mut logs2);
    assert_eq!(fov_x, 90.0);
    assert!(logs2.is_empty());
}

#[test]
fn adjust_fov_4_3_and_5_4_early_return() {
    // 4:3
    let (mut fx, mut fy) = (90.0f32, 75.0f32);
    v_adjust_fov(&mut fx, &mut fy, 640.0, 480.0, false);
    assert_eq!((fx, fy), (90.0, 75.0));
    // 5:4
    let (mut fx, mut fy) = (90.0f32, 75.0f32);
    v_adjust_fov(&mut fx, &mut fy, 500.0, 400.0, false);
    assert_eq!((fx, fy), (90.0, 75.0));
    // early return also wins over lock_x
    let (mut fx, mut fy) = (90.0f32, 75.0f32);
    v_adjust_fov(&mut fx, &mut fy, 640.0, 480.0, true);
    assert_eq!((fx, fy), (90.0, 75.0));
}

#[test]
fn adjust_fov_lock_x_matches_formula() {
    let (mut fx, mut fy) = (90.0f32, 60.0f32);
    v_adjust_fov(&mut fx, &mut fy, 1920.0, 1080.0, true);
    let expected = 2.0
        * ((1920.0 * 3.0) / (1080.0 * 4.0) * (60.0f32 * M_PI / 360.0 * 0.5).tan()).atan()
        * 360.0
        / M_PI;
    assert!(approx(fy, expected, 1e-4), "fy={fy} expected={expected}");
    assert_eq!(fx, 90.0);
}

#[test]
fn adjust_fov_unlock_keeps_or_sets() {
    // Широкий экран: fov_x не уменьшается (остаётся исходным), fov_y не трогается
    // либо ставится пересчитанный — проверяем инварианты C-логики.
    let (mut fx, mut fy) = (90.0f32, 0.0f32);
    v_adjust_fov(&mut fx, &mut fy, 1920.0, 1080.0, false);
    assert!(fx >= 90.0, "fx={fx}");
    assert!(fy == 0.0 || fy > 0.0);
    // Повторный вызов с тем же fx не должен уменьшать его.
    let before = fx;
    let mut fy2 = fy;
    v_adjust_fov(&mut fx, &mut fy2, 1920.0, 1080.0, false);
    assert!(fx >= before || fx == before);
}

#[test]
fn adjust_fov_bad_input_clamped_via_calc() {
    let (mut fx, mut fy) = (500.0f32, 0.0f32);
    v_adjust_fov(&mut fx, &mut fy, 1920.0, 1080.0, false);
    // Первый V_CalcFov внутри сбросил fx в 90, дальше fx >= 90 либо fy выставлен.
    assert!(fx >= 90.0 - 1e-4, "fx={fx}");
}

#[test]
fn concat_identity() {
    let mut out = [[0.0f32; 4]; 4];
    matrix4x4_concat(&mut out, &MATRIX4X4_IDENTITY, &MATRIX4X4_IDENTITY);
    assert_eq!(out, MATRIX4X4_IDENTITY);
}

#[test]
fn concat_translations_add() {
    let mut t1 = [[0.0f32; 4]; 4];
    matrix4x4_create_translate(&mut t1, 1.0, 2.0, 3.0);
    let mut t2 = [[0.0f32; 4]; 4];
    matrix4x4_create_translate(&mut t2, 10.0, 20.0, 30.0);
    let mut out = [[0.0f32; 4]; 4];
    matrix4x4_concat(&mut out, &t1, &t2);
    // out = t1 * t2: трансляция в [0][3],[1][3],[2][3] суммируется.
    assert!(approx(out[0][3], 11.0, 1e-5), "{}", out[0][3]);
    assert!(approx(out[1][3], 22.0, 1e-5));
    assert!(approx(out[2][3], 33.0, 1e-5));
    assert!(approx(out[0][0], 1.0, 1e-6));
}

#[test]
fn create_projection_entries() {
    let mut m = [[9.0f32; 4]; 4];
    matrix4x4_create_projection(&mut m, 2.0, -2.0, 1.0, -1.0, 1.0, 11.0);
    assert!(approx(m[0][0], 2.0 * 1.0 / 4.0, 1e-6));
    assert!(approx(m[1][1], 2.0 * 1.0 / 2.0, 1e-6));
    assert!(approx(m[2][2], -(11.0 + 1.0) / 10.0, 1e-6));
    assert!(approx(m[0][2], 0.0, 1e-6));
    assert!(approx(m[1][2], 0.0, 1e-6));
    assert_eq!(m[3][2], -1.0);
    assert!(approx(m[2][3], -(2.0 * 11.0 * 1.0) / 10.0, 1e-6));
    assert_eq!(m[3][3], 0.0);
    assert_eq!(m[0][1], 0.0);
    assert_eq!(m[2][0], 0.0);
}

#[test]
fn create_projection_offset_terms() {
    let mut m = [[0.0f32; 4]; 4];
    matrix4x4_create_projection(&mut m, 3.0, 1.0, 5.0, 1.0, 1.0, 3.0);
    assert!(approx(m[0][2], (3.0 + 1.0) / (3.0 - 1.0), 1e-6));
    assert!(approx(m[1][2], (5.0 + 1.0) / (5.0 - 1.0), 1e-6));
}

#[test]
fn create_ortho_entries() {
    let mut m = [[9.0f32; 4]; 4];
    matrix4x4_create_ortho(&mut m, -2.0, 2.0, -1.0, 1.0, 1.0, 11.0);
    assert!(approx(m[0][0], 2.0 / 4.0, 1e-6));
    assert!(approx(m[1][1], 2.0 / 2.0, 1e-6));
    assert!(approx(m[2][2], -2.0 / 10.0, 1e-6));
    assert_eq!(m[3][3], 1.0);
    assert!(approx(m[0][3], 0.0, 1e-6));
    assert!(approx(m[1][3], 0.0, 1e-6));
    assert!(approx(m[2][3], -(11.0 + 1.0) / 10.0, 1e-6));
    assert_eq!(m[0][1], 0.0);
    assert_eq!(m[3][2], 0.0);
}

#[test]
fn create_modelview_entries() {
    let mut m = [[9.0f32; 4]; 4];
    matrix4x4_create_modelview(&mut m);
    let expected: Matrix4x4 = [
        [0.0, -1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [-1.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    assert_eq!(m, expected);
}

#[test]
fn to_from_array_gl_roundtrip_and_order() {
    let src: Matrix4x4 = [
        [1.0, 2.0, 3.0, 4.0],
        [5.0, 6.0, 7.0, 8.0],
        [9.0, 10.0, 11.0, 12.0],
        [13.0, 14.0, 15.0, 16.0],
    ];
    let mut arr = [0.0f32; 16];
    matrix4x4_to_array_float_gl(&src, &mut arr);
    // GL column-major: arr = [in00,in10,in20,in30, in01,...]
    assert_eq!(
        arr,
        [1.0, 5.0, 9.0, 13.0, 2.0, 6.0, 10.0, 14.0, 3.0, 7.0, 11.0, 15.0, 4.0, 8.0, 12.0, 16.0]
    );
    let mut back = [[0.0f32; 4]; 4];
    matrix4x4_from_array_float_gl(&mut back, &arr);
    assert_eq!(back, src);
}

#[test]
fn create_translate_scale_entries() {
    let mut t = [[9.0f32; 4]; 4];
    matrix4x4_create_translate(&mut t, 7.0, 8.0, 9.0);
    assert_eq!(t[0][0], 1.0);
    assert_eq!(t[1][1], 1.0);
    assert_eq!(t[2][2], 1.0);
    assert_eq!(t[3][3], 1.0);
    assert_eq!((t[0][3], t[1][3], t[2][3]), (7.0, 8.0, 9.0));
    assert_eq!(t[3][0], 0.0);

    let mut s = [[9.0f32; 4]; 4];
    matrix4x4_create_scale(&mut s, 3.0);
    assert_eq!((s[0][0], s[1][1], s[2][2], s[3][3]), (3.0, 3.0, 3.0, 1.0));

    let mut s3 = [[9.0f32; 4]; 4];
    matrix4x4_create_scale3(&mut s3, 2.0, 3.0, 4.0);
    assert_eq!((s3[0][0], s3[1][1], s3[2][2], s3[3][3]), (2.0, 3.0, 4.0, 1.0));
}

#[test]
fn create_rotate_zero_angle_is_identity() {
    let mut m = [[9.0f32; 4]; 4];
    matrix4x4_create_rotate(&mut m, 0.0, 0.0, 0.0, 1.0);
    assert!(approx_mat(&m, &MATRIX4X4_IDENTITY, 1e-6));
}

#[test]
fn create_rotate_90_about_z() {
    // C: angle *= -pi/180 => -90 град; sin=-1, cos~0.
    let mut m = [[0.0f32; 4]; 4];
    matrix4x4_create_rotate(&mut m, 90.0, 0.0, 0.0, 1.0);
    assert!(approx(m[0][0], 0.0, 1e-5), "{}", m[0][0]);
    assert!(approx(m[0][1], -1.0, 1e-5), "{}", m[0][1]); // z*s = -1
    assert!(approx(m[1][0], 1.0, 1e-5), "{}", m[1][0]); // -z*s = 1
    assert!(approx(m[1][1], 0.0, 1e-5));
    assert!(approx(m[2][2], 1.0, 1e-5));
    assert_eq!(m[3][3], 1.0);
}

#[test]
fn create_rotate_nonnormalized_axis_same_as_normalized() {
    let mut a = [[0.0f32; 4]; 4];
    let mut b = [[0.0f32; 4]; 4];
    matrix4x4_create_rotate(&mut a, 45.0, 0.0, 0.0, 5.0);
    matrix4x4_create_rotate(&mut b, 45.0, 0.0, 0.0, 1.0);
    assert!(approx_mat(&a, &b, 1e-6));
}

#[test]
fn create_rotate_zero_axis_quirk() {
    // len==0: len не пересчитывается, ось остаётся (0,0,0) -> diag = cos, off-diag 0.
    let mut m = [[0.0f32; 4]; 4];
    matrix4x4_create_rotate(&mut m, 0.0, 0.0, 0.0, 0.0);
    assert!(approx_mat(&m, &MATRIX4X4_IDENTITY, 1e-6));
}

#[test]
fn concat_translate_rotate_scale3_on_identity() {
    let mut m = MATRIX4X4_IDENTITY;
    matrix4x4_concat_translate(&mut m, 1.0, 2.0, 3.0);
    let mut t = [[0.0f32; 4]; 4];
    matrix4x4_create_translate(&mut t, 1.0, 2.0, 3.0);
    assert!(approx_mat(&m, &t, 1e-6));

    let mut m = MATRIX4X4_IDENTITY;
    matrix4x4_concat_scale(&mut m, 2.0);
    assert_eq!((m[0][0], m[1][1], m[2][2]), (2.0, 2.0, 2.0));

    let mut m = MATRIX4X4_IDENTITY;
    matrix4x4_concat_scale3(&mut m, 2.0, 3.0, 4.0);
    assert_eq!((m[0][0], m[1][1], m[2][2]), (2.0, 3.0, 4.0));

    let mut m = MATRIX4X4_IDENTITY;
    matrix4x4_concat_rotate(&mut m, 90.0, 0.0, 0.0, 1.0);
    let mut r = [[0.0f32; 4]; 4];
    matrix4x4_create_rotate(&mut r, 90.0, 0.0, 0.0, 1.0);
    assert!(approx_mat(&m, &r, 1e-6));
}

#[test]
fn concat_translate_after_scale_applies_to_out() {
    // out = Scale * Translate: трансляция масштабируется строкой out.
    let mut m = [[0.0f32; 4]; 4];
    matrix4x4_create_scale(&mut m, 2.0);
    matrix4x4_concat_translate(&mut m, 1.0, 0.0, 0.0);
    assert!(approx(m[0][3], 2.0, 1e-5), "{}", m[0][3]);
    assert!(approx(m[0][0], 2.0, 1e-6));
}

#[test]
fn copy_macro_helper() {
    let mut out = [[0.0f32; 4]; 4];
    let src: Matrix4x4 = [
        [1.0, 2.0, 3.0, 4.0],
        [5.0, 6.0, 7.0, 8.0],
        [9.0, 10.0, 11.0, 12.0],
        [13.0, 14.0, 15.0, 16.0],
    ];
    matrix4x4_copy(&mut out, &src);
    assert_eq!(out, src);
}
