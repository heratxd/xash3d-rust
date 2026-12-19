//! Порт `xash3d/engine/client/gl_rmath.c` (326 строк, renderer mathlib).
//!
//! Вся математика перенесена реально, на `f32` (как C `float`):
//! FOV (`V_CalcFov`/`V_AdjustFov`) и приватные матричные операции рендерера
//! (`Matrix4x4_Concat`, проекция/орто/модельвью, транслейт/ротейт/скейл и
//! их concat-варианты, конверсия в GL-массив).
//!
//! Локальные dedup-типы (свести к скелету движка при интеграции):
//! - [`Vec3`] / `vec3_t` — DEDUP wave1G: реэкспорт канона `xtypes`
//!   (в самом файле `gl_rmath.c` векторы не используются).
//! - [`Matrix4x4`] / `matrix4x4` / `cmatrix4x4` — dedup `matrix4x4`
//!   (`mathlib.h`: `typedef float matrix4x4[4][4]`, const-версия —
//!   `cmatrix4x4`).
//! - [`M_PI`], [`deg2rad`], [`rad2deg`], [`sin_cos`] — dedup макросов
//!   `DEG2RAD`/`RAD2DEG` и функции `SinCos` (`mathlib.h`/`mathlib.c`).
//! - [`matrix4x4_copy`] — dedup макроса `Matrix4x4_Copy` (`mathlib.h`).
//!
//! Глобалы движка: `cls.demoplayback` + `MsgDev(D_ERROR, ...)` в
//! `V_CalcFov` заменены параметром `demo_playback` и опциональным sink'ом
//! логов в `*_logged`-вариантах; базовые варианты молча клампят плохой FOV
//! в `90.0` (см. NEEDS в SUMMARY.md).

#![forbid(unsafe_code)]

// ---------------------------------------------------------------------------
// Vec3 (DEDUP wave1G: canon xtypes)
// ---------------------------------------------------------------------------

/// DEDUP wave1G: identical local def removed -> canon re-export.
/// `Vec3{x,y,z:f32}` repr(C), `vec3_t = Vec3`; canon gives `new`/`ZERO`/
/// `from_array`/`to_array` (локальные `from_array`/`to_array` были `const fn`,
/// у канона — обычные `fn`; все вызовы в крейте/тестах не в const-контексте),
/// `From<[f32;3]>`/обратно, `Index`/`IndexMut` (panic вне `0..3` — текст
/// сообщения без индекса, поведение прежнее).
pub use xtypes::{Vec3, vec3_t};

// ---------------------------------------------------------------------------
// mathlib.h / mathlib.c (dedup)
// ---------------------------------------------------------------------------

/// C: `M_PI` (`mathlib.h`) — `(float)3.14159265358979323846`.
pub const M_PI: f32 = 3.14159265358979323846;

/// C: `M_PI2` (`mathlib.h`) — `(float)6.28318530717958647692`.
pub const M_PI2: f32 = 6.28318530717958647692;

/// C-макрос: `DEG2RAD(x) = (x) * (M_PI / 180.f)`.
pub fn deg2rad(x: f32) -> f32 {
    x * (M_PI / 180.0)
}

/// C-макрос: `RAD2DEG(x) = (x) * (180.f / M_PI)`.
pub fn rad2deg(x: f32) -> f32 {
    x * (180.0 / M_PI)
}

/// C: `SinCos(radians, &sine, &cosine)` (`mathlib.c`) — на Linux
/// `sincosf`, иначе пара `sinf`/`cosf`; в Rust — [`f32::sin_cos`].
/// Возвращает `(sin, cos)`.
pub fn sin_cos(radians: f32) -> (f32, f32) {
    radians.sin_cos()
}

// ---------------------------------------------------------------------------
// matrix4x4 (dedup mathlib.h)
// ---------------------------------------------------------------------------

/// C: `matrix4x4` — `float[4][4]` (строка × столбец, как в оригинале).
/// KEPT local (DEDUP wave1G): nested `[[f32; 4]; 4]` против плоского
/// канонического `matrix4x4 = [f32; 16]`; вся арифметика индексирует `[r][c]`.
pub type Matrix4x4 = [[f32; 4]; 4];

/// C: `matrix4x4` (имя из C, для удобства порта).
#[allow(non_camel_case_types)]
pub type matrix4x4 = Matrix4x4;

/// C: `cmatrix4x4` — const-версия `matrix4x4`.
#[allow(non_camel_case_types)]
pub type cmatrix4x4 = Matrix4x4;

/// C: `matrix4x4_identity` (`mathlib.h`/`gl_local.h` наполнение вне этого
/// файла) — единичная матрица; используется макросом `Matrix4x4_LoadIdentity`.
pub const MATRIX4X4_IDENTITY: Matrix4x4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// C-макрос: `Matrix4x4_Copy(out, in)` = `Q_memcpy(out, in, sizeof(matrix4x4))`.
pub fn matrix4x4_copy(out: &mut Matrix4x4, inp: &Matrix4x4) {
    *out = *inp;
}

// ---------------------------------------------------------------------------
// FOV
// ---------------------------------------------------------------------------

fn v_calc_fov_impl(
    fov_x: &mut f32,
    width: f32,
    height: f32,
    demo_playback: bool,
    mut logs: Option<&mut Vec<String>>,
) -> f32 {
    if *fov_x < 1.0 || *fov_x > 170.0 {
        if !demo_playback {
            if let Some(logs) = logs.as_deref_mut() {
                // C: MsgDev(D_ERROR, "V_CalcFov: bad fov %g!\n", *fov_x)
                // до сброса; Rust "{}" вместо "%g" (для типичных значений
                // совпадает).
                logs.push(format!("D_ERROR: V_CalcFov: bad fov {}!", *fov_x));
            }
        }
        *fov_x = 90.0;
    }

    let x = width / (deg2rad(*fov_x) * 0.5).tan();
    let half_fov_y = (height / x).atan();

    rad2deg(half_fov_y) * 2.0
}

/// C: `V_CalcFov(fov_x, width, height)` — вертикальный FOV из горизонтального.
/// Плохой `*fov_x` (вне `[1, 170]`) молча сбрасывается в `90.0`
/// (`MsgDev`/`cls.demoplayback` — см. [`v_calc_fov_logged`]).
pub fn v_calc_fov(fov_x: &mut f32, width: f32, height: f32) -> f32 {
    v_calc_fov_impl(fov_x, width, height, false, None)
}

/// Как [`v_calc_fov`], но плохой FOV при `!demo_playback` пишется в `logs`
/// (эквивалент C-вызова `MsgDev(D_ERROR, ...)`).
pub fn v_calc_fov_logged(
    fov_x: &mut f32,
    width: f32,
    height: f32,
    demo_playback: bool,
    logs: &mut Vec<String>,
) -> f32 {
    v_calc_fov_impl(fov_x, width, height, demo_playback, Some(logs))
}

fn v_adjust_fov_impl(
    fov_x: &mut f32,
    fov_y: &mut f32,
    width: f32,
    height: f32,
    lock_x: bool,
    demo_playback: bool,
    mut logs: Option<&mut Vec<String>>,
) {
    if width * 3.0 == 4.0 * height || width * 4.0 == height * 5.0 {
        // 4:3 or 5:4 ratio
        return;
    }

    if lock_x {
        *fov_y = 2.0
            * ((width * 3.0) / (height * 4.0)
                * (*fov_y * M_PI / 360.0 * 0.5).tan())
            .atan()
            * 360.0
            / M_PI;
        return;
    }

    let y = v_calc_fov_impl(fov_x, 640.0, 480.0, demo_playback, logs.as_deref_mut());
    let x = *fov_x;

    *fov_x = v_calc_fov_impl(fov_x, height, width, demo_playback, logs);
    if *fov_x < x {
        *fov_x = x;
    } else {
        *fov_y = y;
    }
}

/// C: `V_AdjustFov(fov_x, fov_y, width, height, lock_x)`.
/// Для 4:3 и 5:4 — ранний выход без изменений; при `lock_x` пересчитывается
/// только `fov_y`, иначе `fov_x` не уменьшается ниже исходного (логика 1-в-1).
pub fn v_adjust_fov(fov_x: &mut f32, fov_y: &mut f32, width: f32, height: f32, lock_x: bool) {
    v_adjust_fov_impl(fov_x, fov_y, width, height, lock_x, false, None)
}

/// Как [`v_adjust_fov`], но внутренние вызовы `V_CalcFov` при плохом FOV
/// и `!demo_playback` пишут в `logs` (эквивалент `MsgDev(D_ERROR, ...)`).
pub fn v_adjust_fov_logged(
    fov_x: &mut f32,
    fov_y: &mut f32,
    width: f32,
    height: f32,
    lock_x: bool,
    demo_playback: bool,
    logs: &mut Vec<String>,
) {
    v_adjust_fov_impl(fov_x, fov_y, width, height, lock_x, demo_playback, Some(logs));
}

// ---------------------------------------------------------------------------
// Matrix4x4 operations (private to renderer)
// ---------------------------------------------------------------------------

/// C: `Matrix4x4_Concat(out, in1, in2)` — произведение матриц, развёрнуто
/// 1-в-1 (тот же порядок сложений из 4 слагаемых, `f32` exact).
/// В Rust `out` не может алиасить `in1`/`in2` (borrow rules), в C это было
/// возможно и портило результат построчной записью.
pub fn matrix4x4_concat(out: &mut Matrix4x4, in1: &Matrix4x4, in2: &Matrix4x4) {
    let mut o = [[0.0f32; 4]; 4];
    o[0][0] = in1[0][0] * in2[0][0] + in1[0][1] * in2[1][0] + in1[0][2] * in2[2][0] + in1[0][3] * in2[3][0];
    o[0][1] = in1[0][0] * in2[0][1] + in1[0][1] * in2[1][1] + in1[0][2] * in2[2][1] + in1[0][3] * in2[3][1];
    o[0][2] = in1[0][0] * in2[0][2] + in1[0][1] * in2[1][2] + in1[0][2] * in2[2][2] + in1[0][3] * in2[3][2];
    o[0][3] = in1[0][0] * in2[0][3] + in1[0][1] * in2[1][3] + in1[0][2] * in2[2][3] + in1[0][3] * in2[3][3];
    o[1][0] = in1[1][0] * in2[0][0] + in1[1][1] * in2[1][0] + in1[1][2] * in2[2][0] + in1[1][3] * in2[3][0];
    o[1][1] = in1[1][0] * in2[0][1] + in1[1][1] * in2[1][1] + in1[1][2] * in2[2][1] + in1[1][3] * in2[3][1];
    o[1][2] = in1[1][0] * in2[0][2] + in1[1][1] * in2[1][2] + in1[1][2] * in2[2][2] + in1[1][3] * in2[3][2];
    o[1][3] = in1[1][0] * in2[0][3] + in1[1][1] * in2[1][3] + in1[1][2] * in2[2][3] + in1[1][3] * in2[3][3];
    o[2][0] = in1[2][0] * in2[0][0] + in1[2][1] * in2[1][0] + in1[2][2] * in2[2][0] + in1[2][3] * in2[3][0];
    o[2][1] = in1[2][0] * in2[0][1] + in1[2][1] * in2[1][1] + in1[2][2] * in2[2][1] + in1[2][3] * in2[3][1];
    o[2][2] = in1[2][0] * in2[0][2] + in1[2][1] * in2[1][2] + in1[2][2] * in2[2][2] + in1[2][3] * in2[3][2];
    o[2][3] = in1[2][0] * in2[0][3] + in1[2][1] * in2[1][3] + in1[2][2] * in2[2][3] + in1[2][3] * in2[3][3];
    o[3][0] = in1[3][0] * in2[0][0] + in1[3][1] * in2[1][0] + in1[3][2] * in2[2][0] + in1[3][3] * in2[3][0];
    o[3][1] = in1[3][0] * in2[0][1] + in1[3][1] * in2[1][1] + in1[3][2] * in2[2][1] + in1[3][3] * in2[3][1];
    o[3][2] = in1[3][0] * in2[0][2] + in1[3][1] * in2[1][2] + in1[3][2] * in2[2][2] + in1[3][3] * in2[3][2];
    o[3][3] = in1[3][0] * in2[0][3] + in1[3][1] * in2[1][3] + in1[3][2] * in2[2][3] + in1[3][3] * in2[3][3];
    *out = o;
}

/// C: `Matrix4x4_CreateProjection(out, xMax, xMin, yMax, yMin, zNear, zFar)`
/// (quake style world orientation). Все 16 элементов перезаписываются.
pub fn matrix4x4_create_projection(
    out: &mut Matrix4x4,
    x_max: f32,
    x_min: f32,
    y_max: f32,
    y_min: f32,
    z_near: f32,
    z_far: f32,
) {
    out[0][0] = (2.0 * z_near) / (x_max - x_min);
    out[1][1] = (2.0 * z_near) / (y_max - y_min);
    out[2][2] = -(z_far + z_near) / (z_far - z_near);
    out[3][3] = 0.0;
    out[0][1] = 0.0;
    out[1][0] = 0.0;
    out[3][0] = 0.0;
    out[0][3] = 0.0;
    out[3][1] = 0.0;
    out[1][3] = 0.0;

    out[2][0] = 0.0;
    out[2][1] = 0.0;
    out[0][2] = (x_max + x_min) / (x_max - x_min);
    out[1][2] = (y_max + y_min) / (y_max - y_min);
    out[3][2] = -1.0;
    out[2][3] = -(2.0 * z_far * z_near) / (z_far - z_near);
}

/// C: `Matrix4x4_CreateOrtho(out, xLeft, xRight, yBottom, yTop, zNear, zFar)`.
/// Все 16 элементов перезаписываются.
pub fn matrix4x4_create_ortho(
    out: &mut Matrix4x4,
    x_left: f32,
    x_right: f32,
    y_bottom: f32,
    y_top: f32,
    z_near: f32,
    z_far: f32,
) {
    out[0][0] = 2.0 / (x_right - x_left);
    out[1][1] = 2.0 / (y_top - y_bottom);
    out[2][2] = -2.0 / (z_far - z_near);
    out[3][3] = 1.0;
    out[0][1] = 0.0;
    out[0][2] = 0.0;
    out[1][0] = 0.0;
    out[1][2] = 0.0;
    out[3][0] = 0.0;
    out[3][1] = 0.0;
    out[3][2] = 0.0;

    out[2][0] = 0.0;
    out[2][1] = 0.0;
    out[0][3] = -(x_right + x_left) / (x_right - x_left);
    out[1][3] = -(y_top + y_bottom) / (y_top - y_bottom);
    out[2][3] = -(z_far + z_near) / (z_far - z_near);
}

/// C: `Matrix4x4_CreateModelview(out)` (quake style world orientation).
pub fn matrix4x4_create_modelview(out: &mut Matrix4x4) {
    out[0][0] = 0.0;
    out[1][1] = 0.0;
    out[2][2] = 0.0;
    out[3][0] = 0.0;
    out[0][3] = 0.0;
    out[3][1] = 0.0;
    out[1][3] = 0.0;
    out[3][2] = 0.0;
    out[2][3] = 0.0;
    out[3][3] = 1.0;
    out[1][0] = 0.0;
    out[0][2] = 0.0;
    out[2][1] = 0.0;
    out[2][0] = -1.0;
    out[0][1] = -1.0;
    out[1][2] = 1.0;
}

/// C: `Matrix4x4_ToArrayFloatGL(in, out[16])` — column-major порядок GL
/// (столбец-в-столбец: `out[1] = in[1][0]` и т.д.).
pub fn matrix4x4_to_array_float_gl(inp: &Matrix4x4, out: &mut [f32; 16]) {
    out[0] = inp[0][0];
    out[1] = inp[1][0];
    out[2] = inp[2][0];
    out[3] = inp[3][0];
    out[4] = inp[0][1];
    out[5] = inp[1][1];
    out[6] = inp[2][1];
    out[7] = inp[3][1];
    out[8] = inp[0][2];
    out[9] = inp[1][2];
    out[10] = inp[2][2];
    out[11] = inp[3][2];
    out[12] = inp[0][3];
    out[13] = inp[1][3];
    out[14] = inp[2][3];
    out[15] = inp[3][3];
}

/// C: `Matrix4x4_FromArrayFloatGL(out, in[16])` — обраная к
/// [`matrix4x4_to_array_float_gl`] операция (column-major GL).
pub fn matrix4x4_from_array_float_gl(out: &mut Matrix4x4, inp: &[f32; 16]) {
    out[0][0] = inp[0];
    out[1][0] = inp[1];
    out[2][0] = inp[2];
    out[3][0] = inp[3];
    out[0][1] = inp[4];
    out[1][1] = inp[5];
    out[2][1] = inp[6];
    out[3][1] = inp[7];
    out[0][2] = inp[8];
    out[1][2] = inp[9];
    out[2][2] = inp[10];
    out[3][2] = inp[11];
    out[0][3] = inp[12];
    out[1][3] = inp[13];
    out[2][3] = inp[14];
    out[3][3] = inp[15];
}

/// C: `Matrix4x4_CreateTranslate(out, x, y, z)`.
pub fn matrix4x4_create_translate(out: &mut Matrix4x4, x: f32, y: f32, z: f32) {
    out[0][0] = 1.0;
    out[0][1] = 0.0;
    out[0][2] = 0.0;
    out[0][3] = x;
    out[1][0] = 0.0;
    out[1][1] = 1.0;
    out[1][2] = 0.0;
    out[1][3] = y;
    out[2][0] = 0.0;
    out[2][1] = 0.0;
    out[2][2] = 1.0;
    out[2][3] = z;
    out[3][0] = 0.0;
    out[3][1] = 0.0;
    out[3][2] = 0.0;
    out[3][3] = 1.0;
}

/// C: `Matrix4x4_CreateRotate(out, angle, x, y, z)` — поворот вокруг оси
/// (ось нормируется; нулевая ось остаётся нулевой как в C); угол в градусах,
/// внутри `angle *= -M_PI/180`, далее `SinCos`.
pub fn matrix4x4_create_rotate(out: &mut Matrix4x4, angle: f32, x: f32, y: f32, z: f32) {
    let mut len = x * x + y * y + z * z;
    if len != 0.0 {
        len = 1.0 / len.sqrt();
    }
    let x = x * len;
    let y = y * len;
    let z = z * len;

    let angle = angle * (-M_PI / 180.0);
    let (s, c) = sin_cos(angle);

    out[0][0] = x * x + c * (1.0 - x * x);
    out[0][1] = x * y * (1.0 - c) + z * s;
    out[0][2] = z * x * (1.0 - c) - y * s;
    out[0][3] = 0.0;

    out[1][0] = x * y * (1.0 - c) - z * s;
    out[1][1] = y * y + c * (1.0 - y * y);
    out[1][2] = y * z * (1.0 - c) + x * s;
    out[1][3] = 0.0;

    out[2][0] = z * x * (1.0 - c) + y * s;
    out[2][1] = y * z * (1.0 - c) - x * s;
    out[2][2] = z * z + c * (1.0 - z * z);
    out[2][3] = 0.0;

    out[3][0] = 0.0;
    out[3][1] = 0.0;
    out[3][2] = 0.0;
    out[3][3] = 1.0;
}

/// C: `Matrix4x4_CreateScale(out, x)` — равномерный масштаб.
pub fn matrix4x4_create_scale(out: &mut Matrix4x4, x: f32) {
    out[0][0] = x;
    out[0][1] = 0.0;
    out[0][2] = 0.0;
    out[0][3] = 0.0;
    out[1][0] = 0.0;
    out[1][1] = x;
    out[1][2] = 0.0;
    out[1][3] = 0.0;
    out[2][0] = 0.0;
    out[2][1] = 0.0;
    out[2][2] = x;
    out[2][3] = 0.0;
    out[3][0] = 0.0;
    out[3][1] = 0.0;
    out[3][2] = 0.0;
    out[3][3] = 1.0;
}

/// C: `Matrix4x4_CreateScale3(out, x, y, z)`.
pub fn matrix4x4_create_scale3(out: &mut Matrix4x4, x: f32, y: f32, z: f32) {
    out[0][0] = x;
    out[0][1] = 0.0;
    out[0][2] = 0.0;
    out[0][3] = 0.0;
    out[1][0] = 0.0;
    out[1][1] = y;
    out[1][2] = 0.0;
    out[1][3] = 0.0;
    out[2][0] = 0.0;
    out[2][1] = 0.0;
    out[2][2] = z;
    out[2][3] = 0.0;
    out[3][0] = 0.0;
    out[3][1] = 0.0;
    out[3][2] = 0.0;
    out[3][3] = 1.0;
}

/// C: `Matrix4x4_ConcatTranslate(out, x, y, z)` — `out = out * Translate`.
pub fn matrix4x4_concat_translate(out: &mut Matrix4x4, x: f32, y: f32, z: f32) {
    let mut base = [[0.0f32; 4]; 4];
    matrix4x4_copy(&mut base, out);
    let mut temp = [[0.0f32; 4]; 4];
    matrix4x4_create_translate(&mut temp, x, y, z);
    matrix4x4_concat(out, &base, &temp);
}

/// C: `Matrix4x4_ConcatRotate(out, angle, x, y, z)` — `out = out * Rotate`.
pub fn matrix4x4_concat_rotate(out: &mut Matrix4x4, angle: f32, x: f32, y: f32, z: f32) {
    let mut base = [[0.0f32; 4]; 4];
    matrix4x4_copy(&mut base, out);
    let mut temp = [[0.0f32; 4]; 4];
    matrix4x4_create_rotate(&mut temp, angle, x, y, z);
    matrix4x4_concat(out, &base, &temp);
}

/// C: `Matrix4x4_ConcatScale(out, x)` — `out = out * Scale(x)`.
pub fn matrix4x4_concat_scale(out: &mut Matrix4x4, x: f32) {
    let mut base = [[0.0f32; 4]; 4];
    matrix4x4_copy(&mut base, out);
    let mut temp = [[0.0f32; 4]; 4];
    matrix4x4_create_scale(&mut temp, x);
    matrix4x4_concat(out, &base, &temp);
}

/// C: `Matrix4x4_ConcatScale3(out, x, y, z)` — `out = out * Scale3(x,y,z)`.
pub fn matrix4x4_concat_scale3(out: &mut Matrix4x4, x: f32, y: f32, z: f32) {
    let mut base = [[0.0f32; 4]; 4];
    matrix4x4_copy(&mut base, out);
    let mut temp = [[0.0f32; 4]; 4];
    matrix4x4_create_scale3(&mut temp, x, y, z);
    matrix4x4_concat(out, &base, &temp);
}
