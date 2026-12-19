use w0_b014::*;

const EPS: f32 = 1e-4;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
fn assert_v(a: Vec3, b: Vec3) {
    assert!(
        (a.x - b.x).abs() <= EPS && (a.y - b.y).abs() <= EPS && (a.z - b.z).abs() <= EPS,
        "got {a:?}, want {b:?}"
    );
}
fn assert_v_exact(a: Vec3, b: Vec3) {
    assert_eq!(a, b);
}
fn assert_m4(a: &Matrix4x4, b: &Matrix4x4) {
    for i in 0..4 {
        for j in 0..4 {
            assert!((a[i][j] - b[i][j]).abs() <= EPS, "[{i}][{j}] {} vs {}", a[i][j], b[i][j]);
        }
    }
}
/// Стандартное умножение 4x4 (для проверки M * M^-1 == I).
fn mul4(a: &Matrix4x4, b: &Matrix4x4) -> Matrix4x4 {
    let mut o = [[0.0f32; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            o[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j] + a[i][3] * b[3][j];
        }
    }
    o
}

#[test]
fn identity_constants_and_flat_layout() {
    assert_eq!(MATRIX3X4_IDENTITY, [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]]);
    assert_eq!(matrix3x4_identity, MATRIX3X4_IDENTITY);
    assert_eq!(matrix4x4_identity, MATRIX4X4_IDENTITY);
    assert_eq!(std::mem::size_of::<Matrix3x4>(), 48);
    assert_eq!(std::mem::size_of::<Matrix4x4>(), 64);
    assert_eq!(std::mem::size_of::<Vec3>(), 12);
    // flat[r*4+c] == m[r][c]
    let m3 = [[1.0, 2.0, 3.0, 4.0], [5.0, 6.0, 7.0, 8.0], [9.0, 10.0, 11.0, 12.0]];
    assert_eq!(matrix3x4_to_flat(&m3), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0]);
    assert_eq!(matrix3x4_from_flat(&matrix3x4_to_flat(&m3)), m3);
    let m4 = [[1.0, 2.0, 3.0, 4.0], [5.0, 6.0, 7.0, 8.0], [9.0, 10.0, 11.0, 12.0], [13.0, 14.0, 15.0, 16.0]];
    assert_eq!(matrix4x4_from_flat(&matrix4x4_to_flat(&m4)), m4);
    assert_eq!(matrix4x4_to_flat(&m4)[15], 16.0);
}

#[test]
fn vec3_struct_basics() {
    let mut a = Vec3::from_array([1.0, 2.0, 3.0]);
    assert_eq!(a[PITCH], 1.0);
    assert_eq!(a[YAW], 2.0);
    assert_eq!(a[ROLL], 3.0);
    a[1] = 20.0;
    assert_eq!(a.to_array(), [1.0, 20.0, 3.0]);
    assert_eq!(<[f32; 3]>::from(a), [1.0, 20.0, 3.0]);
    assert_eq!(Vec3::default(), v(0.0, 0.0, 0.0));
}

#[test]
fn identity_transform_and_out_variants() {
    let p = v(3.0, -2.0, 7.5);
    assert_v_exact(matrix3x4_vector_transform(&MATRIX3X4_IDENTITY, p), p);
    assert_v_exact(matrix4x4_vector_transform(&MATRIX4X4_IDENTITY, p), p);
    assert_v_exact(matrix3x4_vector_itransform(&MATRIX3X4_IDENTITY, p), p);
    assert_v_exact(matrix4x4_vector_rotate(&MATRIX4X4_IDENTITY, p), p);
    let mut out = v(9.0, 9.0, 9.0);
    matrix3x4_vector_transform_out(&MATRIX3X4_IDENTITY, p, &mut out);
    assert_v_exact(out, p);
    matrix4x4_vector_irotate_out(&MATRIX4X4_IDENTITY, p, &mut out);
    assert_v_exact(out, p);
}

#[test]
fn scale_and_translate_known_vectors() {
    // diag(2) + origin(10,20,30)
    let m3: Matrix3x4 = [[2.0, 0.0, 0.0, 10.0], [0.0, 2.0, 0.0, 20.0], [0.0, 0.0, 2.0, 30.0]];
    assert_v_exact(matrix3x4_vector_transform(&m3, v(1.0, 2.0, 3.0)), v(12.0, 24.0, 36.0));
    assert_v_exact(matrix3x4_vector_rotate(&m3, v(1.0, 2.0, 3.0)), v(2.0, 4.0, 6.0));
    // ITransform = R^T*(v-origin) без деления на scale: (2,4,6)*2
    assert_v_exact(matrix3x4_vector_itransform(&m3, v(12.0, 24.0, 36.0)), v(4.0, 8.0, 12.0));
    assert_v_exact(matrix3x4_vector_irotate(&m3, v(12.0, 24.0, 36.0)), v(24.0, 48.0, 72.0));

    let mut m4 = MATRIX4X4_IDENTITY;
    matrix4x4_copy(&mut m4, &MATRIX4X4_IDENTITY);
    m4[0][0] = 2.0;
    m4[1][1] = 2.0;
    m4[2][2] = 2.0;
    matrix4x4_set_origin(&mut m4, 10.0, 20.0, 30.0);
    assert_v_exact(matrix4x4_vector_transform(&m4, v(1.0, 2.0, 3.0)), v(12.0, 24.0, 36.0));
    assert_v_exact(matrix4x4_vector_itransform(&m4, v(12.0, 24.0, 36.0)), v(4.0, 8.0, 12.0));
}

#[test]
fn yaw90_known_vectors() {
    // yaw=90: строки [0,-1,0,10],[1,0,0,0],[0,0,1,0]
    let m = matrix3x4_create_from_entity(v(0.0, 90.0, 0.0), v(10.0, 0.0, 0.0), 1.0);
    assert_v(matrix3x4_vector_transform(&m, v(1.0, 0.0, 0.0)), v(10.0, 1.0, 0.0));
    assert_v(matrix3x4_vector_transform(&m, v(0.0, 1.0, 0.0)), v(9.0, 0.0, 0.0));
    assert_v(matrix3x4_vector_rotate(&m, v(1.0, 0.0, 0.0)), v(0.0, 1.0, 0.0));
    assert_v(matrix3x4_vector_itransform(&m, v(10.0, 1.0, 0.0)), v(1.0, 0.0, 0.0));
    assert_v(matrix3x4_vector_irotate(&m, v(1.0, 0.0, 0.0)), v(0.0, -1.0, 0.0));
}

#[test]
fn concat_identity_and_composition() {
    let a = matrix3x4_create_from_entity(v(10.0, 30.0, 0.0), v(1.0, 2.0, 3.0), 1.5);
    assert_eq!(matrix3x4_concat_transforms(&a, &MATRIX3X4_IDENTITY), a);
    assert_eq!(matrix3x4_concat_transforms(&MATRIX3X4_IDENTITY, &a), a);
    let p = v(4.0, -1.0, 2.0);
    let b = matrix3x4_create_from_entity(v(-20.0, 15.0, 5.0), v(-3.0, 0.0, 7.0), 0.5);
    let composed = matrix3x4_concat_transforms(&a, &b);
    assert_v(
        matrix3x4_vector_transform(&composed, p),
        matrix3x4_vector_transform(&a, matrix3x4_vector_transform(&b, p)),
    );
    let mut out = MATRIX3X4_IDENTITY;
    matrix3x4_concat_transforms_out(&mut out, &a, &b);
    assert_eq!(out, composed);

    // 4x4: identity обеих сторон (строка 3 return-версии нулевая по построению,
    // поэтому сравниваем строки 0..2 и отдельно _out сохраняет строку 3).
    let a4 = matrix4x4_create_from_entity(v(0.0, 90.0, 0.0), v(10.0, 0.0, 0.0), 1.0);
    let c = matrix4x4_concat_transforms(&a4, &MATRIX4X4_IDENTITY);
    for i in 0..3 {
        assert_v(v(c[i][0], c[i][1], c[i][2]), v(a4[i][0], a4[i][1], a4[i][2]));
        assert!((c[i][3] - a4[i][3]).abs() <= EPS);
    }
    let mut o4 = a4;
    matrix4x4_concat_transforms_out(&mut o4, &a4, &MATRIX4X4_IDENTITY);
    for i in 0..3 {
        assert_eq!(o4[i], a4[i]);
    }
    assert_eq!(o4[3], a4[3]);
}

#[test]
fn set_origin_and_origin_from_matrix() {
    let mut m = MATRIX3X4_IDENTITY;
    matrix3x4_set_origin(&mut m, 7.0, 8.0, 9.0);
    assert_eq!(matrix3x4_origin_from_matrix(&m), v(7.0, 8.0, 9.0));
    assert_eq!(m[0][0], 1.0);
    let mut m4 = MATRIX4X4_IDENTITY;
    matrix4x4_set_origin(&mut m4, -1.0, 0.0, 2.5);
    assert_eq!(matrix4x4_origin_from_matrix(&m4), v(-1.0, 0.0, 2.5));
    assert_eq!(m4[3], [0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn from_origin_quat_identity_and_z90() {
    let id = matrix3x4_from_origin_quat(&[0.0, 0.0, 0.0, 1.0], v(5.0, 6.0, 7.0));
    assert_eq!(id, [[1.0, 0.0, 0.0, 5.0], [0.0, 1.0, 0.0, 6.0], [0.0, 0.0, 1.0, 7.0]]);
    // rotZ 90°: q=[0,0,sin45,cos45] -> строки [[0,-1,0],[1,0,0],[0,0,1]]
    let s = std::f32::consts::FRAC_1_SQRT_2;
    let m = matrix3x4_from_origin_quat(&[0.0, 0.0, s, s], v(1.0, 2.0, 3.0));
    let want: Matrix3x4 = [[0.0, -1.0, 0.0, 1.0], [1.0, 0.0, 0.0, 2.0], [0.0, 0.0, 1.0, 3.0]];
    for i in 0..3 {
        for j in 0..4 {
            assert!((m[i][j] - want[i][j]).abs() <= EPS, "[{i}][{j}] {} vs {}", m[i][j], want[i][j]);
        }
    }
    let m4 = matrix4x4_from_origin_quat(&[0.0, 0.0, s, s], v(1.0, 2.0, 3.0));
    assert_eq!(m4[3], [0.0, 0.0, 0.0, 1.0]);
    assert_v(matrix4x4_vector_transform(&m4, v(1.0, 0.0, 0.0)), v(1.0, 3.0, 3.0));
}

#[test]
fn create_from_entity_all_branches() {
    // else: нулевые углы -> scale*I
    let m = matrix3x4_create_from_entity(v(0.0, 0.0, 0.0), v(1.0, 2.0, 3.0), 2.0);
    assert_eq!(m, [[2.0, 0.0, 0.0, 1.0], [0.0, 2.0, 0.0, 2.0], [0.0, 0.0, 2.0, 3.0]]);
    // pitch only 90: [[0,0,1],[0,1,0],[-1,0,0]] + origin
    let m = matrix3x4_create_from_entity(v(90.0, 0.0, 0.0), v(10.0, 0.0, 0.0), 1.0);
    assert_v(matrix3x4_vector_transform(&m, v(1.0, 0.0, 0.0)), v(10.0, 0.0, -1.0));
    assert_v(matrix3x4_vector_transform(&m, v(0.0, 0.0, 1.0)), v(11.0, 0.0, 0.0));
    // roll only 90: [[1,0,0],[0,0,-1],[0,1,0]] (см. формулы C при sy=sp=0)
    let m = matrix3x4_create_from_entity(v(0.0, 0.0, 90.0), v(0.0, 0.0, 0.0), 1.0);
    assert_v(matrix3x4_vector_transform(&m, v(0.0, 1.0, 0.0)), v(0.0, 0.0, 1.0));
    assert_v(matrix3x4_vector_transform(&m, v(0.0, 0.0, 1.0)), v(0.0, -1.0, 0.0));
    // 4x4: строка 3
    let m4 = matrix4x4_create_from_entity(v(0.0, 0.0, 0.0), v(1.0, 2.0, 3.0), 3.0);
    assert_eq!(m4[3], [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(m4[2][2], 3.0);
}

#[test]
fn invert_simple_known_and_roundtrip() {
    // diag(2), origin(2,4,6): scale=1/4, out diag .5, origin (-1,-2,-3)
    let m: Matrix3x4 = [[2.0, 0.0, 0.0, 2.0], [0.0, 2.0, 0.0, 4.0], [0.0, 0.0, 2.0, 6.0]];
    assert_eq!(
        matrix3x4_invert_simple(&m),
        [[0.5, 0.0, 0.0, -1.0], [0.0, 0.5, 0.0, -2.0], [0.0, 0.0, 0.5, -3.0]]
    );
    // yaw90 scale1 origin(10,0,0): inv origin (0,10,0)
    let m = matrix4x4_create_from_entity(v(0.0, 90.0, 0.0), v(10.0, 0.0, 0.0), 1.0);
    let inv = matrix4x4_invert_simple(&m);
    assert_eq!(inv[3], [0.0, 0.0, 0.0, 1.0]);
    let p = v(3.0, -4.0, 5.0);
    assert_v(matrix4x4_vector_transform(&inv, matrix4x4_vector_transform(&m, p)), p);
    // 3x4 roundtrip на общем случае со scale=2, yaw+pitch (roll=0 ветка)
    let m3 = matrix3x4_create_from_entity(v(30.0, 40.0, 0.0), v(5.0, -6.0, 7.0), 2.0);
    let inv3 = matrix3x4_invert_simple(&m3);
    assert_v(matrix3x4_vector_transform(&inv3, matrix3x4_vector_transform(&m3, p)), p);
}

#[test]
fn planes_positive_and_standard() {
    let id = MATRIX3X4_IDENTITY;
    let (out, dist) = matrix3x4_transform_positive_plane(&id, v(1.0, 0.0, 0.0), 5.0);
    assert_v_exact(out, v(1.0, 0.0, 0.0));
    assert_eq!(dist, 5.0);
    // diag(2), origin x=10: scale=2, out=(1,0,0), dist = 5*2 + 10 = 20
    let m: Matrix3x4 = [[2.0, 0.0, 0.0, 10.0], [0.0, 2.0, 0.0, 0.0], [0.0, 0.0, 2.0, 0.0]];
    let (out, dist) = matrix3x4_transform_positive_plane(&m, v(1.0, 0.0, 0.0), 5.0);
    assert_v_exact(out, v(1.0, 0.0, 0.0));
    assert_eq!(dist, 20.0);
    let mut om = v(0.0, 0.0, 0.0);
    let mut od = 0.0f32;
    matrix3x4_transform_positive_plane_out(&m, v(1.0, 0.0, 0.0), 5.0, &mut om, &mut od);
    assert_eq!((om, od), (v(1.0, 0.0, 0.0), 20.0));

    let m4: Matrix4x4 = [[2.0, 0.0, 0.0, 10.0], [0.0, 2.0, 0.0, 0.0], [0.0, 0.0, 2.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
    let (out, dist) = matrix4x4_transform_positive_plane(&m4, v(1.0, 0.0, 0.0), 5.0);
    assert_v_exact(out, v(1.0, 0.0, 0.0));
    assert_eq!(dist, 20.0);
    let (_, dist) = matrix4x4_transform_standard_plane(&m4, v(1.0, 0.0, 0.0), 5.0);
    assert_eq!(dist, 0.0); // 5*2 - 10
}

#[test]
fn convert_to_entity_yaw_and_gimbal() {
    let m = matrix4x4_create_from_entity(v(0.0, 90.0, 0.0), v(1.0, 2.0, 3.0), 1.0);
    let (angles, origin) = matrix4x4_convert_to_entity(&m);
    assert_v(angles, v(0.0, 90.0, 0.0));
    assert_v_exact(origin, v(1.0, 2.0, 3.0));

    let (angles, _) = matrix4x4_convert_to_entity(&MATRIX4X4_IDENTITY);
    assert_v_exact(angles, v(0.0, 0.0, 0.0));

    // pitch=90 матрица: xyDist=0 -> gimbal-ветка, yaw из atan2(-m01, m11)=0
    let g: Matrix4x4 = [
        [0.0, 0.0, 1.0, 10.0],
        [0.0, 1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let (angles, origin) = matrix4x4_convert_to_entity(&g);
    assert_v(angles, v(90.0, 0.0, 0.0));
    assert_v_exact(origin, v(10.0, 0.0, 0.0));
    // круг: angles -> matrix -> angles (pitch-only ветка)
    let back = matrix4x4_create_from_entity(angles, origin, 1.0);
    let (a2, o2) = matrix4x4_convert_to_entity(&back);
    assert_v(a2, v(90.0, 0.0, 0.0));
    assert_v_exact(o2, v(10.0, 0.0, 0.0));
}

#[test]
fn transpose_known_and_double() {
    let m: Matrix4x4 = [[1.0, 2.0, 3.0, 4.0], [5.0, 6.0, 7.0, 8.0], [9.0, 10.0, 11.0, 12.0], [13.0, 14.0, 15.0, 16.0]];
    let t = matrix4x4_transpose(&m);
    assert_eq!(t, [[1.0, 5.0, 9.0, 13.0], [2.0, 6.0, 10.0, 14.0], [3.0, 7.0, 11.0, 15.0], [4.0, 8.0, 12.0, 16.0]]);
    assert_eq!(matrix4x4_transpose(&t), m);
    let mut o = MATRIX4X4_IDENTITY;
    matrix4x4_transpose_out(&mut o, &m);
    assert_eq!(o, t);
}

#[test]
fn invert_full_identity_diag_and_permutation() {
    assert_eq!(matrix4x4_invert_full(&MATRIX4X4_IDENTITY), Some(MATRIX4X4_IDENTITY));
    // diag(2,4,5), origin(10,20,30) -> diag(.5,.25,.2), origin(-5,-5,-6)
    let m: Matrix4x4 = [[2.0, 0.0, 0.0, 10.0], [0.0, 4.0, 0.0, 20.0], [0.0, 0.0, 5.0, 30.0], [0.0, 0.0, 0.0, 1.0]];
    let inv = matrix4x4_invert_full(&m).expect("invertible");
    assert_m4(&inv, &[[0.5, 0.0, 0.0, -5.0], [0.0, 0.25, 0.0, -5.0], [0.0, 0.0, 0.2, -6.0], [0.0, 0.0, 0.0, 1.0]]);
    // permutation (swap x/y строк) — свой обратный, нужен пивот r1<->r0
    let p: Matrix4x4 = [[0.0, 1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
    let inv = matrix4x4_invert_full(&p).expect("invertible");
    assert_m4(&inv, &p);
}

#[test]
fn invert_full_general_product_and_singular() {
    let m = matrix4x4_create_from_entity(v(20.0, -35.0, 10.0), v(3.0, -2.0, 9.0), 1.7);
    let inv = matrix4x4_invert_full(&m).expect("invertible");
    assert_m4(&mul4(&m, &inv), &MATRIX4X4_IDENTITY);
    assert_m4(&mul4(&inv, &m), &MATRIX4X4_IDENTITY);
    // _out версия
    let mut o = [[0.0f32; 4]; 4];
    assert!(matrix4x4_invert_full_out(&mut o, &m));
    assert_m4(&o, &inv);
    // сингулярные: нулевая матрица и дублирующаяся строка
    assert_eq!(matrix4x4_invert_full(&[[0.0; 4]; 4]), None);
    let dup: Matrix4x4 = [[1.0, 2.0, 3.0, 4.0], [1.0, 2.0, 3.0, 4.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
    assert_eq!(matrix4x4_invert_full(&dup), None);
    // на false out не трогается
    let mut o = [[7.0f32; 4]; 4];
    assert!(!matrix4x4_invert_full_out(&mut o, &[[0.0; 4]; 4]));
    assert_eq!(o, [[7.0; 4]; 4]);
}

#[test]
fn load_identity_and_copy_macros() {
    let mut m = [[9.0f32; 4]; 3];
    matrix3x4_load_identity(&mut m);
    assert_eq!(m, MATRIX3X4_IDENTITY);
    let mut m4 = [[9.0f32; 4]; 4];
    matrix4x4_load_identity(&mut m4);
    assert_eq!(m4, MATRIX4X4_IDENTITY);
    let src = matrix3x4_create_from_entity(v(0.0, 45.0, 0.0), v(1.0, 1.0, 1.0), 1.0);
    let mut dst = MATRIX3X4_IDENTITY;
    matrix3x4_copy(&mut dst, &src);
    assert_eq!(dst, src);
}
