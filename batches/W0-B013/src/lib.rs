//! Полный порт `xash3d/engine/common/mathlib.c` + `mathlib.h`.
//!
//! Standalone-крейт `w0_b013` (dedup: базовые типы — `xtypes`), без `unsafe`. Все вычисления —
//! `f32`, как C `vec_t` (где C-код использует double `atan2`/`asin`/`acos`/
//! `sin`, промежуточный расчёт делается в `f64` и кастится в `f32`, как
//! присваивание в C `float`-переменную).
//!
//! Скелетный поднабор (`Vec3`, `vector_add`/`vector_subtract`/`vector_scale`/
//! `vector_length`/`dot_product`/`cross_product`/`vector_normalize`/
//! `vector_ma`, конверсии и `Index`) сохранён с теми же именами и
//! сигнатурами, что в `xash3d-rs/src/mathlib.rs`, — интегратор сольёт Vec3.
//!
//! C-макросы с out-параметрами (`VectorAdd(a,b,c)`) здесь — чистые функции,
//! возвращающие значение (`vector_add(a, b)`); это тот же стиль, что скелет.
//! Исключение — `vector_normalize_length2`, где C-семантика «при нуле out
//! не трогается» наблюдаема, поэтому out — `&mut Vec3` (как в C).
//!
//! SSE/NEON-варианты (`SinCosFastVector2/3/4`, `SinFastVector3` под
//! `XASH_VECTORIZE_SINCOS`, полином `sincos_ps`/`sin_ps`) портированы
//! портабельным скалярным путём через `sin_cos`/`f32::sin`: результаты
//! отличаются от SIMD-аппроксимации на ~1e-6 и не бит-в-бит совпадают с ней.
//!
//! Матричные функции `Matrix3x4_*`/`Matrix4x4_*` объявлены в этом
//! `mathlib.h`, но реализованы в `engine/common/matrixlib.c` — это отдельный
//! батч W0-B014. Здесь портированы только типы, identity-константы и
//! макросы `*_Copy`/`*_LoadIdentity` из заголовка; см. SUMMARY.md (NEEDS).

#![allow(non_camel_case_types)] // C-имена типов: vec_t, vec3_t, word, ...

// ---------------------------------------------------------------------------
// Types (xash3d_types.h / mathlib.h)
// ---------------------------------------------------------------------------

pub use xtypes::{quat_t, Vec3, vec_t, vec2_t, vec3_t, vec4_t, word};

/// C: `typedef enum { false, true } qboolean;`
/// Kept local: `bool` alias (call sites/tests use `true`/`false` literals,
/// canon enum would break them).
pub type qboolean = bool;
/// C: `typedef vec_t matrix3x4[3][4];`
/// Kept local: nested `[[f32; 4]; 3]` vs canon flat `[f32; 12]`
/// (identity constants/tests index rows as arrays).
pub type matrix3x4 = [[vec_t; 4]; 3];
/// C: `typedef vec_t matrix4x4[4][4];`
/// Kept local: nested `[[f32; 4]; 4]` vs canon flat `[f32; 16]`, same reason.
pub type matrix4x4 = [[vec_t; 4]; 4];

/// C: `vec3_t vec3_origin = { 0, 0, 0 };`
pub const VEC3_ORIGIN: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };

// ---------------------------------------------------------------------------
// Constants from mathlib.h
// ---------------------------------------------------------------------------

/// C: `#define PITCH 0` (euler angle order)
pub const PITCH: usize = 0;
/// C: `#define YAW 1`
pub const YAW: usize = 1;
/// C: `#define ROLL 2`
pub const ROLL: usize = 2;

/// C: `#define M_PI (float)3.14159265358979323846`
pub const M_PI: f32 = 3.14159265358979323846;
/// C: `#define M_PI2 (float)6.28318530717958647692`
pub const M_PI2: f32 = 6.28318530717958647692;
/// C: `#define M_PI_F ((float)(M_PI))`
pub const M_PI_F: f32 = M_PI;
/// C: `#define M_PI2_F ((float)(M_PI2))`
pub const M_PI2_F: f32 = M_PI2;

/// C: `#define SIDE_FRONT 0`
pub const SIDE_FRONT: i32 = 0;
/// C: `#define SIDE_BACK 1`
pub const SIDE_BACK: i32 = 1;
/// C: `#define SIDE_ON 2`
pub const SIDE_ON: i32 = 2;
/// C: `#define SIDE_CROSS -2`
pub const SIDE_CROSS: i32 = -2;

/// C: `#define PLANE_X 0` // 0 - 2 are axial planes
pub const PLANE_X: i32 = 0;
/// C: `#define PLANE_Y 1` // 3 needs alternate calc
pub const PLANE_Y: i32 = 1;
/// C: `#define PLANE_Z 2`
pub const PLANE_Z: i32 = 2;
/// C: `#define PLANE_NONAXIAL 3`
pub const PLANE_NONAXIAL: i32 = 3;

/// C: `#define EQUAL_EPSILON 0.001f`
pub const EQUAL_EPSILON: f32 = 0.001;
/// C: `#define STOP_EPSILON 0.1f`
pub const STOP_EPSILON: f32 = 0.1;
/// C: `#define ON_EPSILON 0.1f`
pub const ON_EPSILON: f32 = 0.1;

/// C: `#define RAD_TO_STUDIO (32768.0 / M_PI)`
pub const RAD_TO_STUDIO: f32 = 32768.0 / M_PI;
/// C: `#define STUDIO_TO_RAD (M_PI / 32768.0)`
pub const STUDIO_TO_RAD: f32 = M_PI / 32768.0;

/// C: `#define nanmask (255<<23)`
pub const NANMASK: u32 = 255 << 23;

/// C: `#define RAD2DEG( x ) ((float)(x) * (float)(180.f / M_PI))`
pub const RAD2DEG_FACTOR: f32 = 180.0 / M_PI;
/// C: `#define DEG2RAD( x ) ((float)(x) * (float)(M_PI / 180.f))`
pub const DEG2RAD_FACTOR: f32 = M_PI / 180.0;

// ---------------------------------------------------------------------------
// Macro-conversions (mathlib.h)
// ---------------------------------------------------------------------------

/// C: макрос `RAD2DEG( x )`.
pub fn rad2deg(x: f32) -> f32 {
    x * RAD2DEG_FACTOR
}

/// C: макрос `DEG2RAD( x )`.
pub fn deg2rad(x: f32) -> f32 {
    x * DEG2RAD_FACTOR
}

/// C: макрос `Q_rint(x)` — округление «0.5 от нуля»: `x<0 ? (int)(x-0.5f) : (int)(x+0.5f)`.
/// Каст C транкирует к нулю (как Rust `as`), но при переполнении/NaN в C — UB,
/// а Rust насыщает (`as i32`); расхождение только в недостижимых для C-игры случаях.
pub fn q_rint(x: f32) -> i32 {
    if x < 0.0 { (x - 0.5) as i32 } else { (x + 0.5) as i32 }
}

/// C: макрос `IS_NAN(x)` — `((*(int *)&x)&nanmask)==nanmask`.
/// ВНИМАНИЕ: маска проверяет только экспоненту, поэтому `f32::INFINITY`
/// тоже даёт `true` — это дословная семантика C, а не «настоящий» NaN-тест.
pub fn is_nan(x: f32) -> bool {
    (x.to_bits() & NANMASK) == NANMASK
}

/// C: макрос `VectorIsNAN(v)`.
pub fn vector_is_nan(v: Vec3) -> bool {
    is_nan(v.x) || is_nan(v.y) || is_nan(v.z)
}

// ---------------------------------------------------------------------------
// Skeleton subset (frozen names/signatures)
// ---------------------------------------------------------------------------

/// C: `VectorAdd` macro.
pub fn vector_add(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 { x: a.x + b.x, y: a.y + b.y, z: a.z + b.z }
}

/// C: `VectorSubtract` macro.
pub fn vector_subtract(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 { x: a.x - b.x, y: a.y - b.y, z: a.z - b.z }
}

/// C: `VectorScale` macro (in-place in C; pure here).
pub fn vector_scale(v: Vec3, s: f32) -> Vec3 {
    Vec3 { x: v.x * s, y: v.y * s, z: v.z * s }
}

/// C: `VectorLength` macro (`sqrt(DotProduct(a, a))`).
pub fn vector_length(v: Vec3) -> f32 {
    dot_product(v, v).sqrt()
}

/// C: `DotProduct` macro.
pub fn dot_product(a: Vec3, b: Vec3) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

/// C: `CrossProduct` macro.
pub fn cross_product(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.y * b.z - a.z * b.y,
        y: a.z * b.x - a.x * b.z,
        z: a.x * b.y - a.y * b.x,
    }
}

/// C: `VectorNormalize` macro (in-place in C; pure here). Нулевой вектор —
/// нулевой (C умножает на 0.0f); NaN распространится через деление.
pub fn vector_normalize(v: Vec3) -> Vec3 {
    let length = vector_length(v);
    if length == 0.0 {
        VEC3_ORIGIN
    } else {
        vector_scale(v, 1.0 / length)
    }
}

/// C: `VectorMA` macro: `c = a + scale * b`.
pub fn vector_ma(a: Vec3, scale: f32, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.x + scale * b.x,
        y: a.y + scale * b.y,
        z: a.z + scale * b.z,
    }
}

// ---------------------------------------------------------------------------
// Остальные макросы из mathlib.h
// ---------------------------------------------------------------------------

/// C: макрос `DotProductAbs(x,y)` — `abs(x0*y0)+abs(x1*y1)+abs(x2*y2)`.
/// В C `abs` — целочисленный (`int`), каждое произведение сначала
/// транкируется к `int`, сумма — `int`; макрос в движке нигде не используется.
/// Сохранено дословно: возврат `i32`, переполнение/NaN в C — UB, здесь
/// Rust-каст насыщает, `wrapping_abs`/`wrapping_add` не паникуют.
pub fn dot_product_abs(a: Vec3, b: Vec3) -> i32 {
    let t = |v: f32| (v as i32).wrapping_abs();
    t(a.x * b.x)
        .wrapping_add(t(a.y * b.y))
        .wrapping_add(t(a.z * b.z))
}

/// C: макрос `DotProductFabs(x,y)` — сумма `fabs` произведений.
pub fn dot_product_fabs(a: Vec3, b: Vec3) -> f32 {
    (a.x * b.x).abs() + (a.y * b.y).abs() + (a.z * b.z).abs()
}

/// C: макрос `Vector2Subtract(a,b,c)`.
pub fn vector2_subtract(a: vec2_t, b: vec2_t) -> vec2_t {
    [a[0] - b[0], a[1] - b[1]]
}

/// C: макрос `Vector2Add(a,b,c)`.
pub fn vector2_add(a: vec2_t, b: vec2_t) -> vec2_t {
    [a[0] + b[0], a[1] + b[1]]
}

/// C: макрос `Vector2Copy(a,b)`.
pub fn vector2_copy(a: vec2_t) -> vec2_t {
    [a[0], a[1]]
}

/// C: макрос `VectorCopy(a,b)`.
pub fn vector_copy(a: Vec3) -> Vec3 {
    Vec3 { x: a.x, y: a.y, z: a.z }
}

/// C: макрос `Vector4Copy(a,b)`.
pub fn vector4_copy(a: vec4_t) -> vec4_t {
    [a[0], a[1], a[2], a[3]]
}

/// C: макрос `VectorCompare(v1,v2)` — равенство всех трёх компонент (`==` у f32).
pub fn vector_compare(a: Vec3, b: Vec3) -> bool {
    a.x == b.x && a.y == b.y && a.z == b.z
}

/// C: макрос `VectorDivide(in, d, out)` = `VectorScale(in, 1.0f/(d), out)`.
/// При `d == 0` делитель — `inf` (IEEE), как в C.
pub fn vector_divide(v: Vec3, d: f32) -> Vec3 {
    vector_scale(v, 1.0 / d)
}

/// C: макрос `VectorMax(a)` — `max(a[0], max(a[1], a[2]))`, где `max` из
/// `port.h` — тернарный: `((a) > (b)) ? (a) : (b)` (NaN ведёт себя как в C).
pub fn vector_max(v: Vec3) -> f32 {
    let yz = if v.y > v.z { v.y } else { v.z };
    if v.x > yz { v.x } else { yz }
}

/// C: макрос `VectorAvg(a)` — `(a[0] + a[1] + a[2]) / 3`.
pub fn vector_avg(v: Vec3) -> f32 {
    (v.x + v.y + v.z) / 3.0
}

/// C: макрос `VectorLength2(a)` = `DotProduct(a, a)`.
pub fn vector_length2(v: Vec3) -> f32 {
    dot_product(v, v)
}

/// C: макрос `VectorDistance2(a, b)` — квадрат расстояния.
pub fn vector_distance2(a: Vec3, b: Vec3) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    let dz = a.z - b.z;
    dx * dx + dy * dy + dz * dz
}

/// C: макрос `VectorDistance(a, b)` = `sqrt(VectorDistance2(a, b))`.
pub fn vector_distance(a: Vec3, b: Vec3) -> f32 {
    vector_distance2(a, b).sqrt()
}

/// C: макрос `Vector2Average(a,b,o)` — покомпонентное `(a+b)*0.5`.
pub fn vector2_average(a: vec2_t, b: vec2_t) -> vec2_t {
    [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]
}

/// C: макрос `VectorAverage(a,b,o)`.
pub fn vector_average(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: (a.x + b.x) * 0.5,
        y: (a.y + b.y) * 0.5,
        z: (a.z + b.z) * 0.5,
    }
}

/// C: макрос `Vector2Set(v, x, y)`.
pub fn vector2_set(x: f32, y: f32) -> vec2_t {
    [x, y]
}

/// C: макрос `VectorSet(v, x, y, z)`.
pub fn vector_set(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3 { x, y, z }
}

/// C: макрос `Vector4Set(v, a, b, c, d)`.
pub fn vector4_set(a: f32, b: f32, c: f32, d: f32) -> vec4_t {
    [a, b, c, d]
}

/// C: макрос `VectorClear(x)` — все компоненты в 0.
pub fn vector_clear() -> Vec3 {
    Vec3 { x: 0.0, y: 0.0, z: 0.0 }
}

/// C: макрос `Vector2Lerp(v1, lerp, v2, c)` — `v1 + lerp*(v2-v1)` по компонентам.
pub fn vector2_lerp(v1: vec2_t, lerp: f32, v2: vec2_t) -> vec2_t {
    [v1[0] + lerp * (v2[0] - v1[0]), v1[1] + lerp * (v2[1] - v1[1])]
}

/// C: макрос `VectorLerp(v1, lerp, v2, c)`.
pub fn vector_lerp(v1: Vec3, lerp: f32, v2: Vec3) -> Vec3 {
    Vec3 {
        x: v1.x + lerp * (v2.x - v1.x),
        y: v1.y + lerp * (v2.y - v1.y),
        z: v1.z + lerp * (v2.z - v1.z),
    }
}

/// C: макрос `VectorNormalize2(v, dest)` — как `VectorNormalize`, но в отдельный
/// out. При нулевой длине `ilength` остаётся 0.0f, поэтому dest — нулевой вектор.
pub fn vector_normalize2(v: Vec3) -> Vec3 {
    let length = vector_length(v);
    let ilength = if length != 0.0 { 1.0 / length } else { 0.0 };
    vector_scale(v, ilength)
}

/// C: макрос `VectorNormalizeFast(v)` — через приблизительный [`rsqrt`].
/// Нулевой вектор: `rsqrt(0)==0`, результат нулевой.
pub fn vector_normalize_fast(v: Vec3) -> Vec3 {
    let ilength = rsqrt(dot_product(v, v));
    vector_scale(v, ilength)
}

/// C: макрос `VectorNegate(x, y)` — `y = -x`.
pub fn vector_negate(v: Vec3) -> Vec3 {
    Vec3 { x: -v.x, y: -v.y, z: -v.z }
}

/// C: макрос `VectorM(scale1, b1, c)` — просто `scale1 * b1`
/// (аргументы в C идут scale-первым, в отличие от `vector_scale(v, s)`).
pub fn vector_m(scale: f32, b: Vec3) -> Vec3 {
    vector_scale(b, scale)
}

/// C: макрос `VectorMAMAM(scale1, b1, scale2, b2, scale3, b3, c)`.
pub fn vector_mamam(s1: f32, b1: Vec3, s2: f32, b2: Vec3, s3: f32, b3: Vec3) -> Vec3 {
    Vec3 {
        x: s1 * b1.x + s2 * b2.x + s3 * b3.x,
        y: s1 * b1.y + s2 * b2.y + s3 * b3.y,
        z: s1 * b1.z + s2 * b2.z + s3 * b3.z,
    }
}

/// C: макрос `VectorIsNull(v)` — все компоненты `== 0.0f`.
pub fn vector_is_null(v: Vec3) -> bool {
    v.x == 0.0 && v.y == 0.0 && v.z == 0.0
}

/// C: макрос `Vector2IsNull(v)`.
pub fn vector2_is_null(v: vec2_t) -> bool {
    v[0] == 0.0 && v[1] == 0.0
}

/// C: макрос `MakeRGBA(out, x, y, z, w)` = `Vector4Set`.
pub fn make_rgba(x: f32, y: f32, z: f32, w: f32) -> vec4_t {
    vector4_set(x, y, z, w)
}

/// C: макросы `boundmax(num, high)` / `boundmin(num, low)` / `bound(low, num, high)`
/// из `mathlib.h` — тернарные, поэтому NaN проходит как в C:
/// `boundmax(NaN, h) == h`, `boundmin(NaN, l) == l`.
pub fn bound_max<T: PartialOrd + Copy>(num: T, high: T) -> T {
    if num < high { num } else { high }
}

/// C: макрос `boundmin(num, low)`.
pub fn bound_min<T: PartialOrd + Copy>(num: T, low: T) -> T {
    if num >= low { num } else { low }
}

/// C: макрос `bound(low, num, high)` = `boundmin(boundmax(num, high), low)`.
/// Работает и для `int`, и для `float`, как в C.
pub fn bound<T: PartialOrd + Copy>(low: T, num: T, high: T) -> T {
    bound_min(bound_max(num, high), low)
}

/// C: `mplane_t` из `com_model.h` — минимальная структура, нужная макросам
/// `PlaneDist`/`PlaneDiff` (поля `normal`/`dist`/`type`).
/// integrator: сверить с реальной `mplane_t` (`type`/`signbits` там `byte`, pad[2]).
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct mplane_t {
    pub normal: Vec3,
    pub dist: f32,
    /// C: `byte type;` // for fast side tests (0..2 axial, 3 nonaxial)
    pub typ: u8,
    /// C: `byte signbits;`
    pub signbits: u8,
    /// C: `byte pad[2];`
    pub pad: [u8; 2],
}

/// C: макрос `PlaneDist(point, plane)` — при `type < 3` берёт координату
/// `point[type]`, иначе `DotProduct(point, plane->normal)`.
pub fn plane_dist(point: Vec3, plane: &mplane_t) -> f32 {
    if plane.typ < 3 {
        point[plane.typ as usize]
    } else {
        dot_product(point, plane.normal)
    }
}

/// C: макрос `PlaneDiff(point, plane)` = `PlaneDist(point, plane) - plane->dist`.
pub fn plane_diff(point: Vec3, plane: &mplane_t) -> f32 {
    plane_dist(point, plane) - plane.dist
}

// ---------------------------------------------------------------------------
// Identity matrices + Copy/LoadIdentity macros from mathlib.h
// (значения — из matrixlib.c, W0-B014; сами Matrix*_функции — там же)
// ---------------------------------------------------------------------------

/// C: `extern const matrix3x4 matrix3x4_identity;` (значение из matrixlib.c)
pub const MATRIX3X4_IDENTITY: matrix3x4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
];

/// C: `extern const matrix4x4 matrix4x4_identity;` (значение из matrixlib.c)
pub const MATRIX4X4_IDENTITY: matrix4x4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// C: макрос `Matrix3x4_Copy(out, in)` = `Q_memcpy`.
pub fn matrix3x4_copy(mat: matrix3x4) -> matrix3x4 {
    mat
}

/// C: макрос `Matrix3x4_LoadIdentity(mat)` = копия `matrix3x4_identity`.
pub fn matrix3x4_load_identity() -> matrix3x4 {
    MATRIX3X4_IDENTITY
}

/// C: макрос `Matrix4x4_Copy(out, in)` = `Q_memcpy`.
pub fn matrix4x4_copy(mat: matrix4x4) -> matrix4x4 {
    mat
}

/// C: макрос `Matrix4x4_LoadIdentity(mat)` = копия `matrix4x4_identity`.
pub fn matrix4x4_load_identity() -> matrix4x4 {
    MATRIX4X4_IDENTITY
}

// ---------------------------------------------------------------------------
// Функции из mathlib.c
// ---------------------------------------------------------------------------

/// C: `anglemod(a)` — `(360.0f/65536) * ((int)(a*(65536/360.0f)) & 65535)`.
/// Приведение к `int` транкирует к нулю; для огромных/NaN в C — UB,
/// Rust `as i32` насыщает (NaN даёт 0). Отрицательные углы попадают в
/// `[0, 360)` за счёт `& 65535` на дополнении до двух.
pub fn anglemod(a: f32) -> f32 {
    let scaled = (a * (65536.0f32 / 360.0f32)) as i32;
    (360.0f32 / 65536.0f32) * ((scaled & 65535) as f32)
}

/// C: `FloatToHalf(v)` — битовый алгоритм как в C (транкейт мантиссы, без
/// округления; переполнение экспоненты даёт мусорные биты — сохранено).
/// Сдвиг `>= 32` при крошечных `e` в C — UB (x86 маскирует счётчик);
/// здесь портабельно даёт 0, что совпадает с математическим результатом.
pub fn float_to_half(v: f32) -> word {
    let i = v.to_bits();
    let e = (i >> 23) & 0x00ff;
    let m = i & 0x007f_ffff;
    let mut h: u32 = if e <= 127 - 15 {
        let shift = 127 - 14 - e;
        if shift >= 32 {
            0
        } else {
            ((m | 0x0080_0000) >> shift) >> 13
        }
    } else {
        (i >> 13) & 0x3fff
    };
    h |= (i >> 16) & 0xc000;
    h as u16
}

/// C: `HalfToFloat(h)` — обратный битовый алгоритм как в C.
/// НЕ полноценный IEEE half: `inf`/`NaN` полукопии превращаются в обычные
/// числа (например `0x7c00 -> 65536.0`), денормалы считаются показанным
/// циклом. Все операции — `u32 wrapping`, как беззнаковая арифметика C.
pub fn half_to_float(h: word) -> f32 {
    let mut f: u32 = ((h as u32) << 16) & 0x8000_0000;
    let em = (h as u32) & 0x7fff;
    if em > 0x03ff {
        f |= (em << 13).wrapping_add((127 - 15) << 23);
    } else {
        let mut m = em & 0x03ff;
        if m != 0 {
            let mut e = (em >> 10) & 0x1f;
            while (m & 0x0400) == 0 {
                m <<= 1;
                e = e.wrapping_sub(1);
            }
            m &= 0x3ff;
            f |= (e.wrapping_add(127 - 14) << 23) | (m << 13);
        }
    }
    f32::from_bits(f)
}

/// C: `SignbitsForPlane(normal)` — бит i выставлен, если `normal[i] < 0`.
pub fn signbits_for_plane(normal: Vec3) -> i32 {
    let mut bits = 0i32;
    for i in 0..3 {
        if normal[i] < 0.0 {
            bits |= 1 << i;
        }
    }
    bits
}

/// C: `NearestPOW(value, roundDown)` — ближайшая степень двойки не меньше
/// value (или не больше при roundDown); `value <= 0` даёт 1.
/// Переполнение при value около INT_MAX в C — UB; здесь цикл останавливается
/// на 2^30 (NEEDS: расхождение только в UB-зоне).
pub fn nearest_pow(value: i32, round_down: qboolean) -> i32 {
    if value <= 0 {
        return 1;
    }
    let mut n: i32 = 1;
    while n < value {
        if n > i32::MAX / 2 {
            break;
        }
        n <<= 1;
    }
    if round_down && n > value {
        n >>= 1;
    }
    n
}

/// C: `RemapVal(val, A, B, C, D)` = `C + (D - C) * (val - A) / (B - A)`.
/// `B == A` даёт inf/NaN по IEEE — как в C.
pub fn remap_val(val: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    c + (d - c) * (val - a) / (b - a)
}

/// C: `ApproachVal(target, value, speed)` — шаг к target не больше speed.
/// При отрицательном speed ведёт себя по формуле C (шагает прочь) — сохранено.
pub fn approach_val(target: f32, value: f32, speed: f32) -> f32 {
    let delta = target - value;
    if delta > speed {
        value + speed
    } else if delta < -speed {
        value - speed
    } else {
        target
    }
}

/// C: `rsqrt(number)` — Quake fast inverse sqrt, одна итерация Ньютона,
/// битовый хак `0x5f3759df - (i >> 1)` (арифметический сдвиг signed `int`).
/// `number == 0` даёт 0. Для отрицательных/NaN — тот же мусор, что в C на gcc.
pub fn rsqrt(number: f32) -> f32 {
    if number == 0.0 {
        return 0.0;
    }
    let x = number * 0.5;
    let i = number.to_bits() as i32;
    let i = 0x5f37_59dfi32.wrapping_sub(i >> 1);
    let mut y = f32::from_bits(i as u32);
    y = y * (1.5 - (x * y * y)); // first iteration
    y
}

/// C: `SinCos(radians, sine, cosine)` — здесь кортеж `(sin, cos)`.
/// Портабельно: `sinf`/`cosf` (на Linux C зовёт `sincosf` — те же значения).
pub fn sin_cos(radians: f32) -> (f32, f32) {
    (radians.sin(), radians.cos())
}

/// C: `SinCosFastVector4` (только под `XASH_VECTORIZE_SINCOS`, SSE/NEON
/// `sincos_ps`). Портабельный скалярный путь: `sin_cos` по компонентам;
/// НЕ бит-в-бит совпадает с SIMD-полиномом (~1e-6).
pub fn sin_cos_fast_vector4(r1: f32, r2: f32, r3: f32, r4: f32) -> (vec4_t, vec4_t) {
    let (s0, c0) = sin_cos(r1);
    let (s1, c1) = sin_cos(r2);
    let (s2, c2) = sin_cos(r3);
    let (s3, c3) = sin_cos(r4);
    ([s0, s1, s2, s3], [c0, c1, c2, c3])
}

/// C: `SinCosFastVector3` (см. [`sin_cos_fast_vector4`], скалярный путь).
pub fn sin_cos_fast_vector3(r1: f32, r2: f32, r3: f32) -> ([f32; 3], [f32; 3]) {
    let (s0, c0) = sin_cos(r1);
    let (s1, c1) = sin_cos(r2);
    let (s2, c2) = sin_cos(r3);
    ([s0, s1, s2], [c0, c1, c2])
}

/// C: `SinCosFastVector2` (см. [`sin_cos_fast_vector4`], скалярный путь).
pub fn sin_cos_fast_vector2(r1: f32, r2: f32) -> (vec2_t, vec2_t) {
    let (s0, c0) = sin_cos(r1);
    let (s1, c1) = sin_cos(r2);
    ([s0, s1], [c0, c1])
}

/// C: `SinFastVector3` (определена только в .c под `XASH_VECTORIZE_SINCOS`,
/// в заголовке не объявлена; используется внутри `QuaternionSlerp`).
/// Скалярный путь через `f32::sin`.
pub fn sin_fast_vector3(r1: f32, r2: f32, r3: f32) -> [f32; 3] {
    [r1.sin(), r2.sin(), r3.sin()]
}

/// C: `VectorNormalizeLength2(v, out)` — возвращает длину; normalizes в out
/// ТОЛЬКО если длина ненулевая (в C при нуле `out` не трогается!). NaN-длина
/// в C истинна (`if (length)`), поэтому out перезаписывается NaN — как здесь
/// (`length != 0.0` истинно для NaN).
pub fn vector_normalize_length2(v: Vec3, out: &mut Vec3) -> f32 {
    let length = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
    if length != 0.0 {
        let ilength = 1.0 / length;
        *out = Vec3 { x: v.x * ilength, y: v.y * ilength, z: v.z * ilength };
    }
    length
}

/// C: макрос `VectorNormalizeLength(v)` = `VectorNormalizeLength2(v, v)`
/// (in-place; возвращает длину, макрос в C значение отбрасывает).
pub fn vector_normalize_length(v: &mut Vec3) -> f32 {
    let src = *v;
    vector_normalize_length2(src, v)
}

/// C: `VectorVectors(forward, right, up)` — здесь `(right, up)`.
/// forward НЕ нормализуется (как в C); right строится из forward и
/// ортогонализируется вычитанием `d * forward`, затем нормализуется.
pub fn vector_vectors(forward: Vec3) -> (Vec3, Vec3) {
    let mut right = Vec3 { x: forward.z, y: -forward.x, z: forward.y };
    let d = dot_product(forward, right);
    right = vector_ma(right, -d, forward);
    right = vector_normalize(right);
    let up = cross_product(right, forward);
    (right, up)
}

/// C: `AngleVectors(angles, forward, right, up)` — angles в ГРАДУСАХ
/// `[pitch, yaw, roll]`; здесь кортеж `(forward, right, up)`.
/// В C любой out может быть NULL (пропускается) — в Rust все три всегда есть.
pub fn angle_vectors(angles: Vec3) -> (Vec3, Vec3, Vec3) {
    let (sy, cy) = sin_cos(deg2rad(angles[YAW]));
    let (sp, cp) = sin_cos(deg2rad(angles[PITCH]));
    let (sr, cr) = sin_cos(deg2rad(angles[ROLL]));

    let forward = Vec3 { x: cp * cy, y: cp * sy, z: -sp };
    let right = Vec3 {
        x: -1.0 * sr * sp * cy + -1.0 * cr * -sy,
        y: -1.0 * sr * sp * sy + -1.0 * cr * cy,
        z: -1.0 * sr * cp,
    };
    let up = Vec3 {
        x: cr * sp * cy + -sr * -sy,
        y: cr * sp * sy + -sr * cy,
        z: cr * cp,
    };
    (forward, right, up)
}

/// C: `VectorAngles(forward, angles)` — `[pitch, yaw, 0]`.
/// В C при NULL forward/angles angles очищается — в Rust forward всегда есть.
/// Квирк C сохранён: при `x==0 && y==0` pitch равен 90 при `z>0`, иначе 270
/// (в т.ч. для нулевого вектора). C считает через double `atan2`, поэтому
/// здесь промежуточный `f64`.
pub fn vector_angles(forward: Vec3) -> Vec3 {
    let (pitch, yaw): (f32, f32);
    if forward.y == 0.0 && forward.x == 0.0 {
        yaw = 0.0;
        pitch = if forward.z > 0.0 { 90.0 } else { 270.0 };
    } else {
        let mut yaw64 = (forward.y as f64).atan2(forward.x as f64) * 180.0 / (M_PI as f64);
        if yaw64 < 0.0 {
            yaw64 += 360.0;
        }
        yaw = yaw64 as f32;
        let tmp = (forward.x * forward.x + forward.y * forward.y).sqrt();
        let mut pitch64 = (forward.z as f64).atan2(tmp as f64) * 180.0 / (M_PI as f64);
        if pitch64 < 0.0 {
            pitch64 += 360.0;
        }
        pitch = pitch64 as f32;
    }
    Vec3 { x: pitch, y: yaw, z: 0.0 }
}

/// C: `VectorsAngles(forward, right, up, angles)` — обратный к [`angle_vectors`]
/// для ортонормированного базиса. Gimbal-lock ветка (`|cos(pitch)| <= eps`)
/// дословно как в C; `asin`/`cos`/`atan2` в C — double, здесь через `f64`/`f32`
/// с той же структурой кастов (`RAD2DEG` кастит аргумент в float).
pub fn vectors_angles(forward: Vec3, right: Vec3, up: Vec3) -> Vec3 {
    let mut pitch = (-(forward.z as f64).asin()) as f32;
    let mut cpitch = (pitch as f64).cos() as f32;
    let (yaw, roll): (f32, f32);
    if cpitch.abs() > EQUAL_EPSILON {
        cpitch = 1.0 / cpitch;
        pitch = rad2deg(pitch);
        yaw = rad2deg((forward.y * cpitch).atan2(forward.x * cpitch));
        roll = rad2deg((-right.z * cpitch).atan2(up.z * cpitch));
    } else {
        pitch = if forward.z > 0.0 { -90.0 } else { 90.0 };
        yaw = rad2deg(right.x.atan2(-right.y));
        roll = 180.0;
    }
    Vec3 { x: pitch, y: yaw, z: roll }
}

/// C: `InterpolateAngles(start, end, output, frac)` — по пути в <=180°:
/// `d = start-end` (с однократной коррекцией на ±360), `out = end + d*frac`.
/// Квирки как в C: ровно ±180 не корректируется; `frac=0` даёт end, не start.
pub fn interpolate_angles(start: Vec3, end: Vec3, frac: f32) -> Vec3 {
    let mut out = VEC3_ORIGIN;
    for i in 0..3 {
        let ang1 = start[i];
        let ang2 = end[i];
        let mut d = ang1 - ang2;
        if d > 180.0 {
            d -= 360.0;
        } else if d < -180.0 {
            d += 360.0;
        }
        out[i] = ang2 + d * frac;
    }
    out
}

/// C: `ClearBounds(mins, maxs)` — бого-границы: mins=999999, maxs=-999999.
/// Здесь чистый конструктор `(mins, maxs)`.
pub fn clear_bounds() -> (Vec3, Vec3) {
    (
        Vec3 { x: 999999.0, y: 999999.0, z: 999999.0 },
        Vec3 { x: -999999.0, y: -999999.0, z: -999999.0 },
    )
}

/// C: `AddPointToBounds(v, mins, maxs)` — расширить границы точкой, по компонентам.
pub fn add_point_to_bounds(v: Vec3, mins: Vec3, maxs: Vec3) -> (Vec3, Vec3) {
    let mut mins = mins;
    let mut maxs = maxs;
    for i in 0..3 {
        if v[i] < mins[i] {
            mins[i] = v[i];
        }
        if v[i] > maxs[i] {
            maxs[i] = v[i];
        }
    }
    (mins, maxs)
}

/// C: `BoundsIntersect(...)` — пересечение AABB; касание гранями = пересечение
/// (сравнения строгие `>`/`<`).
pub fn bounds_intersect(mins1: Vec3, maxs1: Vec3, mins2: Vec3, maxs2: Vec3) -> bool {
    if mins1.x > maxs2.x || mins1.y > maxs2.y || mins1.z > maxs2.z {
        return false;
    }
    if maxs1.x < mins2.x || maxs1.y < mins2.y || maxs1.z < mins2.z {
        return false;
    }
    true
}

/// C: `BoundsAndSphereIntersect(mins, maxs, origin, radius)` — ВНИМАНИЕ:
/// это НЕ настоящий тест со сферой, а AABB против AABB, расширенного на
/// radius по каждой оси (как в C). Сохранено дословно.
pub fn bounds_and_sphere_intersect(mins: Vec3, maxs: Vec3, origin: Vec3, radius: f32) -> bool {
    if mins.x > origin.x + radius || mins.y > origin.y + radius || mins.z > origin.z + radius {
        return false;
    }
    if maxs.x < origin.x - radius || maxs.y < origin.y - radius || maxs.z < origin.z - radius {
        return false;
    }
    true
}

/// C: `RadiusFromBounds(mins, maxs)` — длина вектора
/// `(|mins_i| max |maxs_i|)` по компонентам (НЕ от центра бокса).
pub fn radius_from_bounds(mins: Vec3, maxs: Vec3) -> f32 {
    let corner = Vec3 {
        x: if mins.x.abs() > maxs.x.abs() { mins.x.abs() } else { maxs.x.abs() },
        y: if mins.y.abs() > maxs.y.abs() { mins.y.abs() } else { maxs.y.abs() },
        z: if mins.z.abs() > maxs.z.abs() { mins.z.abs() } else { maxs.z.abs() },
    };
    vector_length(corner)
}

/// C: `RotatePointAroundVector(dst, dir, point, degrees)` — вращение точки
/// вокруг оси dir на градусы; dir предполагается единичным (как зовут в C —
/// `VectorVectors` нормализует только right, forward берётся как есть).
/// Арифметика строк сохранена дословно.
pub fn rotate_point_around_vector(dir: Vec3, point: Vec3, degrees: f32) -> Vec3 {
    let angle = deg2rad(degrees);
    let (s, c) = sin_cos(angle);
    let vf = dir;
    let (vr, vu) = vector_vectors(vf);
    let mut dst = VEC3_ORIGIN;

    let t0 = vr.x * c + vu.x * -s;
    let t1 = vr.x * s + vu.x * c;
    dst.x = (t0 * vr.x + t1 * vu.x + vf.x * vf.x) * point.x
        + (t0 * vr.y + t1 * vu.y + vf.x * vf.y) * point.y
        + (t0 * vr.z + t1 * vu.z + vf.x * vf.z) * point.z;

    let t0 = vr.y * c + vu.y * -s;
    let t1 = vr.y * s + vu.y * c;
    dst.y = (t0 * vr.x + t1 * vu.x + vf.y * vf.x) * point.x
        + (t0 * vr.y + t1 * vu.y + vf.y * vf.y) * point.y
        + (t0 * vr.z + t1 * vu.z + vf.y * vf.z) * point.z;

    let t0 = vr.z * c + vu.z * -s;
    let t1 = vr.z * s + vu.z * c;
    dst.z = (t0 * vr.x + t1 * vu.x + vf.z * vf.x) * point.x
        + (t0 * vr.y + t1 * vu.y + vf.z * vf.y) * point.y
        + (t0 * vr.z + t1 * vu.z + vf.z * vf.z) * point.z;

    dst
}

/// C: `AngleQuaternion(angles, q)` — углы из студийной анимации, уже в
/// РАДИАНАХ (в отличие от [`angle_vectors`] здесь НЕТ `DEG2RAD`!).
/// Переменные C названы криво: `sy/cy` — sin/cos от `angles[2]*0.5`,
/// `sp/cp` — от `angles[1]*0.5`, `sr/cr` — от `angles[0]*0.5`; формулы ниже
/// дословно с этой адресацией. Результат `[x, y, z, w]`.
pub fn angle_quaternion(angles: Vec3) -> vec4_t {
    let (sy, cy) = sin_cos(angles[2] * 0.5);
    let (sp, cp) = sin_cos(angles[1] * 0.5);
    let (sr, cr) = sin_cos(angles[0] * 0.5);
    [
        sr * cp * cy - cr * sp * sy, // X
        cr * sp * cy + sr * cp * sy, // Y
        cr * cp * sy - sr * sp * cy, // Z
        cr * cp * cy + sr * sp * sy, // W
    ]
}

/// C: `QuaternionSlerp(p, q, t, qt)` — qt`[x,y,z,w]`. В C `q` неконстантный
/// и может быть отзеркален (`q = -q`) внутри; здесь работаем с копией.
/// Квирки C сохранены все три:
/// 1) зеркалирование по сравнению `|p-q|²` vs `|p+q|²`;
/// 2) при `|1-cosom| <= 1e-6` — линейная интерполяция (не нормируется);
/// 3) в ветке противоположных кватернионов обновляются только
///    `qt[0..3]`, а `qt[3]` остаётся `q[2]` (баг C, сохранён).
/// `acos`/`sin` в C — double; здесь считаются через `f64` от float-аргументов.
pub fn quaternion_slerp(p: vec4_t, q_in: vec4_t, t: f32) -> vec4_t {
    let mut q = q_in;
    let mut a = 0.0f32;
    let mut b = 0.0f32;
    for i in 0..4 {
        a += (p[i] - q[i]) * (p[i] - q[i]);
        b += (p[i] + q[i]) * (p[i] + q[i]);
    }
    if a > b {
        for i in 0..4 {
            q[i] = -q[i];
        }
    }
    let cosom = p[0] * q[0] + p[1] * q[1] + p[2] * q[2] + p[3] * q[3];
    let mut qt = [0.0f32; 4];
    if (1.0f64 + cosom as f64) > 0.000001f64 {
        let (sclp, sclq);
        if (1.0f32 - cosom) > 0.000001f32 {
            let omega = (cosom as f64).acos() as f32;
            let sinom = (omega as f64).sin();
            sclp = (((1.0f32 - t) as f64) * omega as f64).sin() as f32 / sinom as f32;
            sclq = ((t as f64) * omega as f64).sin() as f32 / sinom as f32;
        } else {
            sclp = 1.0 - t;
            sclq = t;
        }
        for i in 0..4 {
            qt[i] = sclp * p[i] + sclq * q[i];
        }
    } else {
        qt[0] = -q[1];
        qt[1] = q[0];
        qt[2] = -q[3];
        qt[3] = q[2];
        let half_pi = 0.5 * M_PI;
        let sclp = ((1.0f32 - t) * half_pi).sin();
        let sclq = (t * half_pi).sin();
        for i in 0..3 {
            qt[i] = sclp * p[i] + sclq * qt[i];
        }
    }
    qt
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32, tol: f32) {
        assert!((a - b).abs() <= tol, "{a} !~ {b} (tol {tol})");
    }
    fn vec_approx(a: Vec3, b: Vec3, tol: f32) {
        approx(a.x, b.x, tol);
        approx(a.y, b.y, tol);
        approx(a.z, b.z, tol);
    }
    fn v(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3::new(x, y, z)
    }

    // --- skeleton subset ---------------------------------------------------

    #[test]
    fn skeleton_basic_ops() {
        let a = v(1.0, 2.0, 3.0);
        let b = v(4.0, 5.0, 6.0);
        assert_eq!(vector_add(a, b), v(5.0, 7.0, 9.0));
        assert_eq!(vector_subtract(b, a), v(3.0, 3.0, 3.0));
        assert_eq!(vector_scale(v(1.0, -2.0, 3.0), 2.0), v(2.0, -4.0, 6.0));
        assert_eq!(vector_scale(a, 0.0), VEC3_ORIGIN);
        assert_eq!(dot_product(a, b), 32.0); // 1*4+2*5+3*6
        assert_eq!(
            cross_product(v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0)),
            v(0.0, 0.0, 1.0)
        );
        assert_eq!(
            cross_product(v(0.0, 1.0, 0.0), v(1.0, 0.0, 0.0)),
            v(0.0, 0.0, -1.0)
        );
        // cross((2,3,4),(5,6,7)) = (3*7-4*6, 4*5-2*7, 2*6-3*5) = (-3, 6, -3)
        assert_eq!(cross_product(v(2.0, 3.0, 4.0), v(5.0, 6.0, 7.0)), v(-3.0, 6.0, -3.0));
        assert_eq!(vector_length(v(3.0, 4.0, 0.0)), 5.0);
        assert_eq!(vector_length(VEC3_ORIGIN), 0.0);
        assert_eq!(vector_ma(v(1.0, 1.0, 1.0), 3.0, v(2.0, 0.0, -1.0)), v(7.0, 1.0, -2.0));
    }

    #[test]
    fn skeleton_normalize_and_conversions() {
        assert_eq!(vector_normalize(VEC3_ORIGIN), VEC3_ORIGIN);
        assert_eq!(vector_normalize(v(3.0, 4.0, 0.0)), v(0.6, 0.8, 0.0));
        assert_eq!(vector_normalize(v(0.0, -5.0, 0.0)), v(0.0, -1.0, 0.0));
        let vec = Vec3::from([1.0, 2.0, 3.0]);
        assert_eq!([vec.x, vec.y, vec.z], [1.0, 2.0, 3.0]);
        assert_eq!(vec[0], 1.0);
        assert_eq!(vec[2], 3.0);
        let arr: [f32; 3] = vec.into();
        assert_eq!(arr, [1.0, 2.0, 3.0]);
        let mut w = VEC3_ORIGIN;
        w[1] = 5.0;
        assert_eq!(w.y, 5.0);
        assert_eq!(vec3_t::new(1.0, 2.0, 3.0), v(1.0, 2.0, 3.0));
    }

    // --- header macros -----------------------------------------------------

    #[test]
    fn macros_2d_4d_set_clear_copy_compare() {
        assert_eq!(vector2_add([1.0, 2.0], [3.0, 4.0]), [4.0, 6.0]);
        assert_eq!(vector2_subtract([3.0, 4.0], [1.0, 2.0]), [2.0, 2.0]);
        assert_eq!(vector2_copy([7.0, -8.0]), [7.0, -8.0]);
        assert_eq!(vector_copy(v(1.0, 2.0, 3.0)), v(1.0, 2.0, 3.0));
        assert_eq!(vector4_copy([1.0, 2.0, 3.0, 4.0]), [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(vector2_set(5.0, 6.0), [5.0, 6.0]);
        assert_eq!(vector_set(1.0, 2.0, 3.0), v(1.0, 2.0, 3.0));
        assert_eq!(vector4_set(1.0, 2.0, 3.0, 4.0), [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(make_rgba(10.0, 20.0, 30.0, 40.0), [10.0, 20.0, 30.0, 40.0]);
        assert_eq!(vector_clear(), VEC3_ORIGIN);
        assert!(vector_compare(v(1.0, 2.0, 3.0), v(1.0, 2.0, 3.0)));
        assert!(!vector_compare(v(1.0, 2.0, 3.0), v(1.0, 2.0, 4.0)));
        assert!(vector_is_null(VEC3_ORIGIN));
        assert!(!vector_is_null(v(0.0, 0.0, 0.5)));
        assert!(vector2_is_null([0.0, 0.0]));
        assert!(!vector2_is_null([0.0, -0.0]) == false); // -0.0 == 0.0 in C too
    }

    #[test]
    fn macros_dot_variants() {
        // DotProductAbs truncates each product to int (C abs(int)): 2.25->2, -2->2
        assert_eq!(dot_product_abs(v(1.5, 2.0, 0.0), v(1.5, -1.0, 9.0)), 4);
        // DotProductFabs keeps fractions
        assert_eq!(dot_product_fabs(v(1.5, 2.0, 3.0), v(1.5, -1.0, 0.5)), 2.25 + 2.0 + 1.5);
        assert_eq!(dot_product(v(1.0, 2.0, 3.0), v(4.0, 5.0, 6.0)), 32.0);
    }

    #[test]
    fn macros_divide_max_avg_distance_average_lerp_negate_m_mamam() {
        assert_eq!(vector_divide(v(2.0, 4.0, 6.0), 2.0), v(1.0, 2.0, 3.0));
        assert!(vector_divide(v(1.0, 0.0, 0.0), 0.0).x.is_infinite());
        assert_eq!(vector_max(v(-1.0, 7.0, 3.0)), 7.0);
        assert_eq!(vector_max(v(5.0, 5.0, -2.0)), 5.0);
        assert_eq!(vector_avg(v(3.0, 6.0, 9.0)), 6.0);
        assert_eq!(vector_length2(v(3.0, 4.0, 0.0)), 25.0);
        // dist2((1,2,3),(4,6,3)) = 9+16+0=25
        assert_eq!(vector_distance2(v(1.0, 2.0, 3.0), v(4.0, 6.0, 3.0)), 25.0);
        assert_eq!(vector_distance(v(1.0, 2.0, 3.0), v(4.0, 6.0, 3.0)), 5.0);
        assert_eq!(vector_distance(VEC3_ORIGIN, VEC3_ORIGIN), 0.0);
        assert_eq!(vector2_average([0.0, 10.0], [10.0, 20.0]), [5.0, 15.0]);
        assert_eq!(vector_average(v(0.0, 0.0, 0.0), v(2.0, 4.0, 6.0)), v(1.0, 2.0, 3.0));
        assert_eq!(vector2_lerp([0.0, 10.0], 0.25, [100.0, 20.0]), [25.0, 12.5]);
        assert_eq!(vector_lerp(v(0.0, 0.0, 0.0), 0.5, v(2.0, 4.0, 6.0)), v(1.0, 2.0, 3.0));
        assert_eq!(vector_lerp(v(1.0, 2.0, 3.0), 0.0, v(9.0, 9.0, 9.0)), v(1.0, 2.0, 3.0));
        assert_eq!(vector_negate(v(1.0, -2.0, 3.0)), v(-1.0, 2.0, -3.0));
        assert_eq!(vector_m(3.0, v(1.0, 2.0, 3.0)), v(3.0, 6.0, 9.0));
        // 1*(1,0,0)+2*(0,1,0)+3*(0,0,1) = (1,2,3)
        assert_eq!(
            vector_mamam(1.0, v(1.0, 0.0, 0.0), 2.0, v(0.0, 1.0, 0.0), 3.0, v(0.0, 0.0, 1.0)),
            v(1.0, 2.0, 3.0)
        );
    }

    #[test]
    fn macros_normalize_variants() {
        assert_eq!(vector_normalize2(v(3.0, 4.0, 0.0)), v(0.6, 0.8, 0.0));
        assert_eq!(vector_normalize2(VEC3_ORIGIN), VEC3_ORIGIN);
        // fast: rsqrt approx, error < ~0.2%
        vec_approx(vector_normalize_fast(v(3.0, 4.0, 0.0)), v(0.6, 0.8, 0.0), 0.005);
        assert_eq!(vector_normalize_fast(VEC3_ORIGIN), VEC3_ORIGIN);
        // normalize_length2: returns length; zero leaves out untouched (sentinel)
        let mut out = v(9.0, 9.0, 9.0);
        assert_eq!(vector_normalize_length2(VEC3_ORIGIN, &mut out), 0.0);
        assert_eq!(out, v(9.0, 9.0, 9.0));
        assert_eq!(vector_normalize_length2(v(3.0, 4.0, 0.0), &mut out), 5.0);
        assert_eq!(out, v(0.6, 0.8, 0.0));
        // normalize_length in-place
        let mut vec = v(0.0, 3.0, 4.0);
        assert_eq!(vector_normalize_length(&mut vec), 5.0);
        assert_eq!(vec, v(0.0, 0.6, 0.8));
        let mut zero = VEC3_ORIGIN;
        assert_eq!(vector_normalize_length(&mut zero), 0.0);
        assert_eq!(zero, VEC3_ORIGIN);
    }

    #[test]
    fn q_rint_and_is_nan() {
        assert_eq!(q_rint(2.5), 3);
        assert_eq!(q_rint(2.4), 2);
        assert_eq!(q_rint(0.5), 1);
        assert_eq!(q_rint(0.4), 0);
        assert_eq!(q_rint(-2.5), -3); // (int)(-3.0)
        assert_eq!(q_rint(-2.4), -2); // (int)(-2.9) truncates toward zero
        assert_eq!(q_rint(-0.5), -1);
        assert_eq!(q_rint(0.0), 0);
        assert!(!is_nan(0.0));
        assert!(!is_nan(1.5));
        assert!(!is_nan(-123.25));
        assert!(is_nan(f32::NAN));
        // C mask checks exponent only: infinity also reads as NAN. Preserve.
        assert!(is_nan(f32::INFINITY));
        assert!(is_nan(f32::NEG_INFINITY));
        assert!(vector_is_nan(v(0.0, f32::NAN, 0.0)));
        assert!(!vector_is_nan(v(1.0, 2.0, 3.0)));
    }

    #[test]
    fn bound_macros_int_float_nan() {
        assert_eq!(bound(0i32, 5, 10), 5);
        assert_eq!(bound(0, -1, 10), 0);
        assert_eq!(bound(0, 11, 10), 10);
        assert_eq!(bound(1, 0, 3), 1);
        assert_eq!(bound(0.0f32, 0.5, 1.0), 0.5);
        assert_eq!(bound(0.0f32, -0.5, 1.2), 0.0);
        assert_eq!(bound(0.0f32, 2.0, 1.2), 1.2);
        assert_eq!(bound_max(5, 10), 5);
        assert_eq!(bound_max(11, 10), 10);
        assert_eq!(bound_min(5, 0), 5);
        assert_eq!(bound_min(-1, 0), 0);
        // ternary semantics with NaN, as in C
        assert_eq!(bound_max(f32::NAN, 10.0), 10.0);
        assert_eq!(bound_min(f32::NAN, 0.0), 0.0);
        // bound_max(NaN,1)=1 (NaN<1 is false), then bound_min(1,0)=1
        assert_eq!(bound(0.0f32, f32::NAN, 1.0), 1.0);
    }

    #[test]
    fn plane_dist_diff() {
        // axial: type 0 -> point.x regardless of normal
        let axial = mplane_t { normal: v(1.0, 0.0, 0.0), dist: 5.0, typ: 0, ..Default::default() };
        assert_eq!(plane_dist(v(7.0, 99.0, 99.0), &axial), 7.0);
        assert_eq!(plane_diff(v(7.0, 99.0, 99.0), &axial), 2.0);
        let axial_y = mplane_t { normal: v(0.0, 1.0, 0.0), dist: -2.0, typ: 1, ..Default::default() };
        assert_eq!(plane_dist(v(9.0, -4.0, 9.0), &axial_y), -4.0);
        assert_eq!(plane_diff(v(9.0, -4.0, 9.0), &axial_y), -2.0);
        // nonaxial: dot with normal
        let diag = mplane_t { normal: v(0.0, 1.0, 0.0), dist: 5.0, typ: 3, ..Default::default() };
        assert_eq!(plane_dist(v(9.0, 7.0, 9.0), &diag), 7.0);
        assert_eq!(plane_diff(v(9.0, 7.0, 9.0), &diag), 2.0);
    }

    #[test]
    fn deg_rad_conversions_and_constants() {
        approx(deg2rad(180.0), M_PI, 1e-6);
        approx(rad2deg(M_PI), 180.0, 1e-4);
        approx(rad2deg(deg2rad(37.0)), 37.0, 1e-4);
        assert_eq!(deg2rad(0.0), 0.0);
        assert_eq!((PITCH, YAW, ROLL), (0, 1, 2));
        assert_eq!((SIDE_FRONT, SIDE_BACK, SIDE_ON, SIDE_CROSS), (0, 1, 2, -2));
        assert_eq!((PLANE_X, PLANE_Y, PLANE_Z, PLANE_NONAXIAL), (0, 1, 2, 3));
        assert_eq!(M_PI2_F, 2.0 * M_PI_F);
        assert_eq!(NANMASK, 0x7f80_0000);
        approx(STUDIO_TO_RAD * RAD_TO_STUDIO, 1.0, 1e-5);
    }

    #[test]
    fn matrix_identity_and_copy_macros() {
        assert_eq!(matrix3x4_load_identity()[0], [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(matrix3x4_load_identity()[1], [0.0, 1.0, 0.0, 0.0]);
        assert_eq!(matrix3x4_load_identity()[2], [0.0, 0.0, 1.0, 0.0]);
        assert_eq!(matrix4x4_load_identity()[3], [0.0, 0.0, 0.0, 1.0]);
        let m = matrix4x4_load_identity();
        assert_eq!(matrix4x4_copy(m), m);
        assert_eq!(matrix3x4_copy(MATRIX3X4_IDENTITY), MATRIX3X4_IDENTITY);
    }

    // --- mathlib.c scalar functions ----------------------------------------

    #[test]
    fn anglemod_cases() {
        assert_eq!(anglemod(0.0), 0.0);
        assert_eq!(anglemod(360.0), 0.0);
        assert_eq!(anglemod(720.0), 0.0);
        assert_eq!(anglemod(180.0), 180.0);
        assert_eq!(anglemod(90.0), 90.0);
        assert_eq!(anglemod(45.0), 45.0);
        assert_eq!(anglemod(-90.0), 270.0);
        assert_eq!(anglemod(-180.0), 180.0);
        // quantized to steps of 360/65536
        approx(anglemod(720.5), 0.49987793, 1e-5);
        approx(anglemod(1.0), 0.99975586, 1e-6); // trunc toward zero: 182 steps, not round
    }

    #[test]
    fn float_half_conversions() {
        // expected values cross-checked against the C implementation
        assert_eq!(float_to_half(0.0), 0x0000);
        assert_eq!(float_to_half(1.0), 0x3c00);
        assert_eq!(float_to_half(-1.0), 0xbc00);
        assert_eq!(float_to_half(2.0), 0x4000);
        assert_eq!(float_to_half(-2.0), 0xc000);
        assert_eq!(float_to_half(0.5), 0x3800);
        assert_eq!(float_to_half(1.5), 0x3e00);
        assert_eq!(float_to_half(3.0), 0x4200);
        assert_eq!(float_to_half(65504.0), 0x7bff);
        assert_eq!(half_to_float(0x3c00), 1.0);
        assert_eq!(half_to_float(0xc000), -2.0);
        assert_eq!(half_to_float(0x4000), 2.0);
        assert_eq!(half_to_float(0x0000), 0.0);
        assert_eq!(half_to_float(0xbc00), -1.0);
        approx(half_to_float(0x3555), 0.33325195, 1e-6);
        approx(half_to_float(0x0001), 5.9604645e-8, 1e-12); // 2^-24 denormal path
        approx(half_to_float(0x03ff), 6.0975552e-5, 1e-9);
        // C quirk (not IEEE): half "inf" 0x7c00 converts to 65536.0
        assert_eq!(half_to_float(0x7c00), 65536.0);
        // roundtrips for exactly representable values
        for x in [0.5f32, 1.0, -1.5, 3.25, -100.0] {
            assert_eq!(half_to_float(float_to_half(x)), x, "roundtrip {x}");
        }
    }

    #[test]
    fn signbits_and_nearest_pow() {
        assert_eq!(signbits_for_plane(v(-1.0, 2.0, -3.0)), 0b101);
        assert_eq!(signbits_for_plane(v(0.0, 0.0, 0.0)), 0);
        assert_eq!(signbits_for_plane(v(-0.5, -1.0, -2.0)), 0b111);
        assert_eq!(signbits_for_plane(v(1.0, 2.0, 3.0)), 0);

        assert_eq!(nearest_pow(0, false), 1);
        assert_eq!(nearest_pow(-7, true), 1);
        assert_eq!(nearest_pow(1, false), 1);
        assert_eq!(nearest_pow(1, true), 1);
        assert_eq!(nearest_pow(2, false), 2);
        assert_eq!(nearest_pow(3, false), 4);
        assert_eq!(nearest_pow(3, true), 2);
        assert_eq!(nearest_pow(16, true), 16);
        assert_eq!(nearest_pow(16, false), 16);
        assert_eq!(nearest_pow(17, false), 32);
        assert_eq!(nearest_pow(17, true), 16);
        assert_eq!(nearest_pow(1024, true), 1024);
        assert_eq!(nearest_pow(1025, true), 1024);
    }

    #[test]
    fn rsqrt_cases() {
        assert_eq!(rsqrt(0.0), 0.0); // special case in C
        // one Newton iteration: values cross-checked against C bit hack
        approx(rsqrt(1.0), 0.99830717, 1e-6);
        approx(rsqrt(4.0), 0.49915358, 1e-6);
        approx(rsqrt(0.25), 1.99661434, 1e-5);
        approx(rsqrt(100.0), 0.09984488, 1e-7);
        // sanity vs true 1/sqrt within 0.5%
        approx(rsqrt(2.0), 1.0 / (2.0f32).sqrt(), 0.005);
    }

    #[test]
    fn sin_cos_and_fast_vectors() {
        let (s, c) = sin_cos(0.0);
        assert_eq!((s, c), (0.0, 1.0));
        let (s, c) = sin_cos(M_PI * 0.5);
        approx(s, 1.0, 1e-6);
        approx(c, 0.0, 1e-6);
        let (s, c) = sin_cos(M_PI);
        approx(s, 0.0, 1e-6);
        approx(c, -1.0, 1e-6);

        // scalar path must match sin_cos componentwise
        let (sins, coss) = sin_cos_fast_vector4(0.1, 0.5, 1.0, 2.0);
        for (i, r) in [0.1f32, 0.5, 1.0, 2.0].iter().enumerate() {
            let (s, c) = sin_cos(*r);
            assert_eq!(sins[i], s);
            assert_eq!(coss[i], c);
        }
        let (s3, c3) = sin_cos_fast_vector3(0.0, M_PI * 0.5, M_PI);
        approx(s3[1], 1.0, 1e-6);
        approx(c3[2], -1.0, 1e-6);
        let (s2, c2) = sin_cos_fast_vector2(0.0, M_PI * 0.5);
        assert_eq!(s2[0], 0.0);
        assert_eq!(c2[0], 1.0);
        approx(s2[1], 1.0, 1e-6);
        let sf = sin_fast_vector3(0.0, M_PI * 0.5, M_PI);
        assert_eq!(sf[0], 0.0);
        approx(sf[1], 1.0, 1e-6);
        approx(sf[2], 0.0, 1e-6);
    }

    #[test]
    fn remap_and_approach() {
        assert_eq!(remap_val(5.0, 0.0, 10.0, 0.0, 100.0), 50.0);
        assert_eq!(remap_val(0.0, 0.0, 10.0, 0.0, 100.0), 0.0);
        assert_eq!(remap_val(10.0, 0.0, 10.0, 0.0, 100.0), 100.0);
        // reversed output range
        assert_eq!(remap_val(5.0, 0.0, 10.0, 100.0, 0.0), 50.0);
        // extrapolated outside [A,B] — no clamp in C
        assert_eq!(remap_val(20.0, 0.0, 10.0, 0.0, 100.0), 200.0);
        assert!(remap_val(0.0, 0.0, 0.0, 0.0, 1.0).is_nan()); // 0/0
        assert!(remap_val(1.0, 0.0, 0.0, 0.0, 1.0).is_infinite()); // 1/0

        assert_eq!(approach_val(10.0, 0.0, 3.0), 3.0);
        assert_eq!(approach_val(1.0, 0.0, 3.0), 1.0);
        assert_eq!(approach_val(-10.0, 0.0, 3.0), -3.0);
        assert_eq!(approach_val(-1.0, 0.0, 3.0), -1.0);
        assert_eq!(approach_val(5.0, 5.0, 3.0), 5.0);
        // negative speed quirk preserved
        assert_eq!(approach_val(10.0, 0.0, -1.0), -1.0);
    }

    #[test]
    fn vector_vectors_cases() {
        let (r, u) = vector_vectors(v(1.0, 0.0, 0.0));
        assert_eq!(r, v(0.0, -1.0, 0.0));
        assert_eq!(u, v(0.0, 0.0, 1.0));
        let (r, u) = vector_vectors(v(0.0, 0.0, 1.0));
        assert_eq!(r, v(1.0, 0.0, 0.0));
        assert_eq!(u, v(0.0, -1.0, 0.0));
        let (r, u) = vector_vectors(v(0.0, 1.0, 0.0));
        assert_eq!(r, v(0.0, 0.0, 1.0));
        assert_eq!(u, v(-1.0, 0.0, 0.0)); // cross((0,0,1),(0,1,0))
        // zero forward -> zero basis (right normalizes to zero, up = cross of zeros)
        let (r, u) = vector_vectors(VEC3_ORIGIN);
        assert_eq!(r, VEC3_ORIGIN);
        assert_eq!(u, VEC3_ORIGIN);
        // non-unit forward: right is normalized, up is NOT unit (cross with forward)
        let (r, u) = vector_vectors(v(2.0, 0.0, 0.0));
        assert_eq!(r, v(0.0, -1.0, 0.0));
        assert_eq!(u, v(0.0, 0.0, 2.0));
    }

    #[test]
    fn angle_vectors_cases() {
        let (f, r, u) = angle_vectors(VEC3_ORIGIN);
        assert_eq!(f, v(1.0, 0.0, 0.0));
        assert_eq!(r, v(0.0, -1.0, 0.0));
        assert_eq!(u, v(0.0, 0.0, 1.0));
        // yaw 90 -> forward +Y, right +X
        let (f, r, u) = angle_vectors(v(0.0, 90.0, 0.0));
        vec_approx(f, v(0.0, 1.0, 0.0), 1e-6);
        vec_approx(r, v(1.0, 0.0, 0.0), 1e-6);
        vec_approx(u, v(0.0, 0.0, 1.0), 1e-6);
        // yaw 180 -> forward -X, right +Y
        let (f, r, _) = angle_vectors(v(0.0, 180.0, 0.0));
        vec_approx(f, v(-1.0, 0.0, 0.0), 1e-6);
        vec_approx(r, v(0.0, 1.0, 0.0), 1e-6);
        // pitch 90 -> forward -Z (pitch positive looks down in this convention)
        let (f, _, _) = angle_vectors(v(90.0, 0.0, 0.0));
        vec_approx(f, v(0.0, 0.0, -1.0), 1e-6);
        // pitch -90 -> forward +Z
        let (f, _, _) = angle_vectors(v(-90.0, 0.0, 0.0));
        vec_approx(f, v(0.0, 0.0, 1.0), 1e-6);
        // roll 90 at yaw/pitch 0: right=(0,-cr,-sr)=(0,0,-1), up=(0,-sr,cr)=(0,-1,0)
        let (_, r, u) = angle_vectors(v(0.0, 0.0, 90.0));
        vec_approx(r, v(0.0, 0.0, -1.0), 1e-6);
        vec_approx(u, v(0.0, -1.0, 0.0), 1e-6);
        // orthonormality for a mixed case
        let (f, r, u) = angle_vectors(v(20.0, 30.0, 10.0));
        approx(vector_length(f), 1.0, 1e-6);
        approx(vector_length(r), 1.0, 1e-6);
        approx(vector_length(u), 1.0, 1e-6);
        approx(dot_product(f, r), 0.0, 1e-6);
        approx(dot_product(f, u), 0.0, 1e-6);
        approx(dot_product(r, u), 0.0, 1e-6);
    }

    #[test]
    fn vector_angles_cases() {
        assert_eq!(vector_angles(v(1.0, 0.0, 0.0)), v(0.0, 0.0, 0.0));
        vec_approx(vector_angles(v(0.0, 1.0, 0.0)), v(0.0, 90.0, 0.0), 1e-4);
        vec_approx(vector_angles(v(-1.0, 0.0, 0.0)), v(0.0, 180.0, 0.0), 1e-4);
        vec_approx(vector_angles(v(0.0, -1.0, 0.0)), v(0.0, 270.0, 0.0), 1e-4);
        // fast case x==y==0
        assert_eq!(vector_angles(v(0.0, 0.0, 1.0)), v(90.0, 0.0, 0.0));
        assert_eq!(vector_angles(v(0.0, 0.0, -1.0)), v(270.0, 0.0, 0.0));
        // C quirk: zero vector also takes the "else 270" branch
        assert_eq!(vector_angles(VEC3_ORIGIN), v(270.0, 0.0, 0.0));
        // pitch from atan2(z, len(xy)): (1,0,1) -> pitch 45
        vec_approx(vector_angles(v(1.0, 0.0, 1.0)), v(45.0, 0.0, 0.0), 1e-4);
        // negative pitch wraps +360 in C: (1,0,-1) -> 315
        vec_approx(vector_angles(v(1.0, 0.0, -1.0)), v(315.0, 0.0, 0.0), 1e-4);
        // consistency with angle_vectors forward: pitch 30 gives forward.z<0,
        // and VectorAngles wraps negative pitch by +360 (range [0,360)) -> 330
        let (f, _, _) = angle_vectors(v(30.0, 40.0, 0.0));
        let a = vector_angles(f);
        approx(a.x, 330.0, 1e-3);
        approx(a.y, 40.0, 1e-3);
        assert_eq!(a.z, 0.0);
    }

    #[test]
    fn vectors_angles_roundtrip_and_gimbal() {
        // yaw stays in atan2 range (-180,180] in C (no +360 wrap) — 200 would come back as -160
        for ang in [v(20.0, 30.0, 10.0), v(-45.0, -160.0, -30.0), v(0.0, 0.0, 0.0), v(10.0, -70.0, 80.0)] {
            let (f, r, u) = angle_vectors(ang);
            let back = vectors_angles(f, r, u);
            vec_approx(back, ang, 1e-3);
        }
        // gimbal: forward straight +Z/+Y-less; pitch = -asin(1) = -90deg, cos = 0
        let (f, r, u) = angle_vectors(v(-90.0, 0.0, 0.0));
        vec_approx(f, v(0.0, 0.0, 1.0), 1e-6);
        let back = vectors_angles(f, r, u);
        assert_eq!(back.x, -90.0); // forward[2] > 0 branch
        assert_eq!(back.z, 180.0); // roll forced in gimbal branch
        // forward -Z: pitch = +90 branch
        let (f, r, u) = angle_vectors(v(90.0, 0.0, 0.0));
        let back = vectors_angles(f, r, u);
        assert_eq!(back.x, 90.0);
        assert_eq!(back.z, 180.0);
    }

    #[test]
    fn interpolate_angles_cases() {
        // wraps the short way: 350 -> 10 passes through 0
        assert_eq!(interpolate_angles(v(350.0, 0.0, 0.0), v(10.0, 0.0, 0.0), 0.5).x, 0.0);
        // reverse direction: out = 350 + 20*0.5 = 360 — C does NOT wrap output to [0,360)
        assert_eq!(interpolate_angles(v(10.0, 0.0, 0.0), v(350.0, 0.0, 0.0), 0.5).x, 360.0);
        assert_eq!(interpolate_angles(v(0.0, 0.0, 0.0), v(90.0, 0.0, 0.0), 0.5).x, 45.0);
        // frac=0 returns end (C formula out = end + d*frac), frac=1 returns start+d
        assert_eq!(interpolate_angles(v(0.0, 0.0, 0.0), v(90.0, 0.0, 0.0), 0.0).x, 90.0);
        assert_eq!(interpolate_angles(v(0.0, 0.0, 0.0), v(90.0, 0.0, 0.0), 1.0).x, 0.0);
        // exactly 180 apart: no wrap correction (strict > / <)
        assert_eq!(interpolate_angles(v(0.0, 0.0, 0.0), v(180.0, 0.0, 0.0), 0.5).x, 90.0);
        // per-component independence
        let out = interpolate_angles(v(350.0, 10.0, 180.0), v(10.0, 350.0, 180.0), 0.5);
        assert_eq!(out, v(0.0, 360.0, 180.0)); // y unwrapped to 360, как в C
    }

    #[test]
    fn bounds_cases() {
        let (mins, maxs) = clear_bounds();
        assert_eq!(mins, v(999999.0, 999999.0, 999999.0));
        assert_eq!(maxs, v(-999999.0, -999999.0, -999999.0));
        let (mins, maxs) = add_point_to_bounds(v(1.0, -2.0, 3.0), mins, maxs);
        assert_eq!(mins, v(1.0, -2.0, 3.0));
        assert_eq!(maxs, v(1.0, -2.0, 3.0));
        let (mins, maxs) = add_point_to_bounds(v(-5.0, 4.0, 0.0), mins, maxs);
        assert_eq!(mins, v(-5.0, -2.0, 0.0));
        assert_eq!(maxs, v(1.0, 4.0, 3.0));

        let a_min = v(0.0, 0.0, 0.0);
        let a_max = v(10.0, 10.0, 10.0);
        assert!(bounds_intersect(a_min, a_max, v(5.0, 5.0, 5.0), v(15.0, 15.0, 15.0)));
        // touching faces count as intersecting (strict comparisons in C)
        assert!(bounds_intersect(a_min, a_max, v(10.0, 0.0, 0.0), v(20.0, 1.0, 1.0)));
        assert!(!bounds_intersect(a_min, a_max, v(11.0, 0.0, 0.0), v(20.0, 1.0, 1.0)));
        assert!(!bounds_intersect(a_min, a_max, v(0.0, 0.0, -20.0), v(1.0, 1.0, -1.0)));
        assert!(bounds_intersect(a_min, a_max, a_min, a_max));

        // sphere test is really an expanded AABB test:
        // center far in x by 6 with radius 5 -> disjoint; radius 6 -> touches
        assert!(!bounds_and_sphere_intersect(v(20.0, 0.0, 0.0), v(30.0, 1.0, 1.0), v(14.0, 0.0, 0.0), 5.0));
        assert!(bounds_and_sphere_intersect(v(20.0, 0.0, 0.0), v(30.0, 1.0, 1.0), v(14.0, 0.0, 0.0), 6.0));
        assert!(bounds_and_sphere_intersect(a_min, a_max, v(5.0, 5.0, 5.0), 0.0));

        // corner = (max(|-3|,|3|), max(0,|4|), max(|-4|,0)) = (3,4,4); len = sqrt(41)
        approx(radius_from_bounds(v(-3.0, 0.0, -4.0), v(3.0, 4.0, 0.0)), 41.0f32.sqrt(), 1e-6);
        assert_eq!(radius_from_bounds(VEC3_ORIGIN, VEC3_ORIGIN), 0.0);
    }

    #[test]
    fn rotate_point_cases() {
        // 0 degrees = identity (unit dir)
        vec_approx(
            rotate_point_around_vector(v(0.0, 0.0, 1.0), v(1.0, 2.0, 3.0), 0.0),
            v(1.0, 2.0, 3.0),
            1e-5,
        );
        // around Z by +90: X -> Y, Y -> -X (right-hand rule)
        vec_approx(rotate_point_around_vector(v(0.0, 0.0, 1.0), v(1.0, 0.0, 0.0), 90.0), v(0.0, 1.0, 0.0), 1e-5);
        vec_approx(rotate_point_around_vector(v(0.0, 0.0, 1.0), v(0.0, 1.0, 0.0), 90.0), v(-1.0, 0.0, 0.0), 1e-5);
        vec_approx(rotate_point_around_vector(v(0.0, 0.0, 1.0), v(1.0, 0.0, 0.0), -90.0), v(0.0, -1.0, 0.0), 1e-5);
        vec_approx(rotate_point_around_vector(v(0.0, 0.0, 1.0), v(1.0, 0.0, 0.0), 180.0), v(-1.0, 0.0, 0.0), 1e-5);
        // around X by +90: Y -> Z, Z -> -Y
        vec_approx(rotate_point_around_vector(v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0), 90.0), v(0.0, 0.0, 1.0), 1e-5);
        vec_approx(rotate_point_around_vector(v(1.0, 0.0, 0.0), v(0.0, 0.0, 1.0), 90.0), v(0.0, -1.0, 0.0), 1e-5);
        // point on the axis stays
        vec_approx(rotate_point_around_vector(v(0.0, 0.0, 1.0), v(0.0, 0.0, 5.0), 90.0), v(0.0, 0.0, 5.0), 1e-5);
        // length preserved for arbitrary unit dir
        let p = rotate_point_around_vector(vector_normalize(v(1.0, 2.0, 3.0)), v(4.0, -1.0, 2.0), 37.0);
        approx(vector_length(p), vector_length(v(4.0, -1.0, 2.0)), 1e-4);
    }

    #[test]
    fn angle_quaternion_cases() {
        // angles are RADIANS here (no DEG2RAD in C)
        assert_eq!(angle_quaternion(VEC3_ORIGIN), [0.0, 0.0, 0.0, 1.0]);
        let pi = core::f32::consts::PI;
        // angles[2] = PI -> pure Z quaternion [0,0,1,0]
        let q = angle_quaternion(v(0.0, 0.0, pi));
        approx(q[0], 0.0, 1e-6);
        approx(q[1], 0.0, 1e-6);
        approx(q[2], 1.0, 1e-6);
        approx(q[3], 0.0, 1e-6);
        // angles[0] = PI -> pure X quaternion [1,0,0,0]
        let q = angle_quaternion(v(pi, 0.0, 0.0));
        approx(q[0], 1.0, 1e-6);
        approx(q[1], 0.0, 1e-6);
        approx(q[2], 0.0, 1e-6);
        approx(q[3], 0.0, 1e-6);
        // angles[1] = PI -> pure Y quaternion [0,1,0,0]
        let q = angle_quaternion(v(0.0, pi, 0.0));
        approx(q[0], 0.0, 1e-6);
        approx(q[1], 1.0, 1e-6);
        approx(q[2], 0.0, 1e-6);
        approx(q[3], 0.0, 1e-6);
        // unit norm for a mixed rotation
        let q = angle_quaternion(v(0.3, -1.2, 2.0));
        let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        approx(n, 1.0, 1e-6);
    }

    #[test]
    fn quaternion_slerp_cases() {
        let ident = [0.0, 0.0, 0.0, 1.0];
        // identical: linear branch (1-cosom == 0)
        assert_eq!(quaternion_slerp(ident, ident, 0.5), ident);
        assert_eq!(quaternion_slerp(ident, ident, 0.25), ident);
        // opposite sign: q gets negated back to p -> identity for any t
        assert_eq!(quaternion_slerp(ident, [0.0, 0.0, 0.0, -1.0], 0.3), ident);
        // halfway from identity to 180deg-X: 90deg-X quaternion
        let ht = core::f32::consts::FRAC_1_SQRT_2; // sin(45deg)
        let q = quaternion_slerp(ident, [1.0, 0.0, 0.0, 0.0], 0.5);
        approx(q[0], ht, 1e-6);
        approx(q[1], 0.0, 1e-6);
        approx(q[2], 0.0, 1e-6);
        approx(q[3], ht, 1e-6);
        // endpoints of the trig branch return p and q (sign-adjusted)
        let p = [0.0, 0.0, 0.0, 1.0];
        let q2 = [0.6, 0.8, 0.0, 0.0];
        let at0 = quaternion_slerp(p, q2, 0.0);
        approx(at0[3], 1.0, 1e-6);
        approx(at0[0], 0.0, 1e-6);
        let at1 = quaternion_slerp(p, q2, 1.0);
        approx(at1[0], 0.6, 1e-6);
        approx(at1[1], 0.8, 1e-6);
        // result stays unit for unit inputs
        let mid = quaternion_slerp(p, q2, 0.37);
        let n = (mid[0] * mid[0] + mid[1] * mid[1] + mid[2] * mid[2] + mid[3] * mid[3]).sqrt();
        approx(n, 1.0, 1e-5);
    }
}
