# W0-B013 — `engine/common/mathlib.c` (653) + `mathlib.h` (219) → Rust

Crate: `batches/W0-B013/`, package `w0_b013`, edition 2021, **zero deps**, без `unsafe`.
Файлы: `Cargo.toml`, `src/lib.rs` (1569 строк incl. тесты), этот `SUMMARY.md`.
Трогалась только `batches/W0-B013/`.

## Счётчики

- **80 `pub fn`** (все вне тестов), **26 `pub const`**, 9 `pub type`, 2 `pub struct`.
- Сверка скриптом по именам функций из `.c`/`.h` (53 имени): присутствуют все,
  кроме 26 матричных `Matrix3x4_*`/`Matrix4x4_*` (см. «Не портировано» ниже).
  Все 60 function-like макросов заголовка имеют Rust-аналог или упомянуты явно.
- Тесты: **26 passed, 0 failed** (`cargo test`), варнингов нет.

## API и статус

### Скелет (frozen, сигнатуры 1-в-1 как в `xash3d-rs/src/mathlib.rs`) — ✅

`Vec3{x,y,z}` (`#[repr(C)]`), `vec3_t = Vec3`, `Vec3::new` (const),
`From<[f32;3]>`, `From<Vec3> for [f32;3]`, `Index`/`IndexMut`,
`VEC3_ORIGIN`, `vector_add`, `vector_subtract`, `vector_scale`,
`vector_length`, `dot_product`, `cross_product`, `vector_normalize`,
`vector_ma`.

### Типы и константы заголовка — ✅

Типы: `vec_t`, `vec2_t`, `vec4_t`, `quat_t`, `word`, `qboolean`,
`matrix3x4`, `matrix4x4`, `vec3_t`, `Vec3`, `mplane_t` (минимальная —
поля `normal/dist/typ/signbits/pad` для `PlaneDist`).
Константы: `PITCH/YAW/ROLL`, `M_PI`, `M_PI2`, `M_PI_F`, `M_PI2_F`,
`SIDE_FRONT/BACK/ON/CROSS`, `PLANE_X/Y/Z/NONAXIAL`,
`EQUAL_EPSILON`, `STOP_EPSILON`, `ON_EPSILON`,
`RAD_TO_STUDIO`, `STUDIO_TO_RAD`, `NANMASK`, `RAD2DEG_FACTOR`, `DEG2RAD_FACTOR`,
`VEC3_ORIGIN`, `MATRIX3X4_IDENTITY`, `MATRIX4X4_IDENTITY`
(значения identity — из `matrixlib.c`, см. ниже).

### Макросы `mathlib.h` → функции — ✅

`rad2deg`, `deg2rad`, `q_rint`, `is_nan`, `vector_is_nan`,
`dot_product_abs`, `dot_product_fabs`, `vector2_subtract`, `vector_add` (скелет),
`vector2_add`, `vector2_copy`, `vector_copy`, `vector4_copy`,
`vector_scale` (скелет), `vector_compare`, `vector_divide`, `vector_max`,
`vector_avg`, `vector_length` (скелет), `vector_length2`, `vector_distance`,
`vector_distance2`, `vector2_average`, `vector_average`, `vector2_set`,
`vector_set`, `vector4_set`, `vector_clear`, `vector2_lerp`, `vector_lerp`,
`vector_normalize` (скелет), `vector_normalize2`, `vector_normalize_fast`,
`vector_normalize_length` (in-place, `&mut`), `vector_negate`, `vector_m`,
`vector_ma` (скелет), `vector_mamam`, `vector_is_null`, `vector2_is_null`,
`make_rgba`, `plane_dist`, `plane_diff`, `bound`/`bound_max`/`bound_min`
(дженерик, как C-макрос для int и float),
`matrix3x4_copy`/`matrix3x4_load_identity`/`matrix4x4_copy`/`matrix4x4_load_identity`.

### Функции `mathlib.c` — ✅

`anglemod`, `float_to_half`, `half_to_float`, `signbits_for_plane`,
`nearest_pow`, `remap_val`, `approach_val`, `rsqrt`, `sin_cos`,
`sin_cos_fast_vector4`, `sin_cos_fast_vector3`, `sin_cos_fast_vector2`,
`sin_fast_vector3` (только в `.c` под `XASH_VECTORIZE_SINCOS`, в заголовке нет),
`vector_normalize_length2`, `vector_vectors`, `angle_vectors`, `vector_angles`,
`vectors_angles`, `interpolate_angles`, `clear_bounds`, `add_point_to_bounds`,
`bounds_intersect`, `bounds_and_sphere_intersect`, `radius_from_bounds`,
`rotate_point_around_vector`, `angle_quaternion`, `quaternion_slerp`.

Стиль: C out-параметры → чистые функции с возвратом (как скелет), кроме
`vector_normalize_length2(v, &mut out)` и `vector_normalize_length(&mut v)`,
где наблюдаема C-семантика «при нуле out не трогается».

### Не портировано (отложено в W0-B014) — ⏸

26 функций `Matrix3x4_VectorTransform`, `..._VectorITransform`,
`..._VectorRotate`, `..._VectorIRotate`, `..._ConcatTransforms`,
`..._FromOriginQuat`, `..._CreateFromEntity`, `..._TransformPositivePlane`,
`..._SetOrigin`, `..._Invert_Simple`, `..._OriginFromMatrix` и аналогичные
`Matrix4x4_*` (+ `Matrix4x4_TransformStandardPlane`, `..._ConvertToEntity`,
`..._Transpose`, `..._Invert_Full`).
Они объявлены в этом `mathlib.h`, но реализованы в `engine/common/matrixlib.c`
(811 строк) — по `INVENTORY.md` это отдельный батч **W0-B014**
(`xash3d-rs/src/engine/common/matrixlib.rs`). В этом крейте есть только типы,
identity-константы и макросы `*_Copy`/`*_LoadIdentity` из заголовка.

### SSE/NEON — портабельный скалярный путь ✅ (с оговоркой)

`SinCosFastVector2/3/4` и `SinFastVector3` в C идут через SIMD `sincos_ps`/`sin_ps`
(`sse_mathfun.h`/`neon_mathfun.h`, только под `XASH_VECTORIZE_SINCOS`) и дают
приблизительные значения. Здесь — скалярные `sin`/`cos` по компонентам:
семантика та же, но **не бит-в-бит** с SIMD-полиномом (расхождение ~1e-6).
`SinCos` аналогично: `sinf`/`cosf` вместо `sincosf`.

## Сохранённые квирки C (дословно, с тестами)

- `IS_NAN`: маска смотрит только экспоненту ⇒ `is_nan(±inf) == true`.
- `DotProductAbs`: C `abs(int)` — каждое произведение транкируется к `int`,
  возврат `i32`; `DotProductFabs` — настоящий float.
- `VectorNormalizeLength2`: при нулевой длине `out` не пишется (тест с sentinel);
  `VectorNormalize`/`VectorNormalize2` при нуле дают нулевой вектор.
- `VectorAngles`: нулевой вектор и `-Z` дают pitch **270**; pitch всегда в `[0,360)`.
- `VectorsAngles`: yaw не заворачивается в `[0,360)` (200° вернётся как −160);
  gimbal-ветка: pitch ∓90, roll = 180.
- `InterpolateAngles`: ровно ±180 не корректируется; результат не заворачивается
  (10→350 на frac=0.5 даёт **360**, не 0); `frac=0` даёт end.
- `AngleQuaternion`: углы в **радианах, без DEG2RAD** (студийная анимация);
  адресация sin/cos по индексам angles[2]/[1]/[0] — как кривые имена переменных в C.
- `QuaternionSlerp`: зеркалирование q копией (C мутировал аргумент);
  ветка противоположных обновляет только `qt[0..3]`, `qt[3] = q[2]` (баг C сохранён);
  при близких кватернионах — линейная интерполяция без нормировки.
- `BoundsAndSphereIntersect` — на самом деле AABB против расширенного AABB, не сфера.
- `RadiusFromBounds` — длина от компонента `max(|mins|,|maxs|)`, не от центра бокса.
- `FloatToHalf`/`HalfToFloat` — битовые алгоритмы C как есть: транкейт мантиссы
  без округления, переполнение и «inf»-полусистема (`0x7c00 → 65536.0`) — не IEEE.
  Сдвиг ≥32 в C — UB; здесь портабельно 0.
- `anglemod`/`q_rint`/`rsqrt`: касты C транкируют к нулю; при переполнении/NaN
  в C UB — здесь Rust-насыщение (`as i32`, NaN→0), единственный класс расхождений.
  `nearest_pow` у INT_MAX останавливается на 2^30 вместо UB-переполнения.
- `ApproachVal` при отрицательном speed шагает прочь — по формуле C.
- `bound*` — тернарная семантика с NaN как в C (`bound(0, NaN, 1) == 1`).
- `VectorVectors`: forward не нормализуется ⇒ up не единичный при неединичном forward.

## Тесты

26 тестов по группам: скелет, 2D/4D-макросы, dot-варианты, normalize-варианты
(включая sentinel и fast), `q_rint`/`is_nan`, `bound` (int/float/NaN), plane,
конверсии градусов, identity-матрицы, `anglemod`, half-конверсии
(значения сверены с компиляцией C-версии), signbits/nearest_pow, `rsqrt`
(значения сверены с битовым хаком C), sin_cos/fast-векторы, remap/approach,
vector_vectors, angle_vectors, vector_angles, vectors_angles (roundtrip+gimbal),
interpolate_angles, bounds, rotate_point, angle_quaternion, quaternion_slerp.

## NEEDS (интегратору)

- Слить локальный `Vec3`/`vec3_t` со скелетным (`xash3d-rs/src/mathlib.rs`):
  поля, `new`, обе `From`, `Index/IndexMut`, `VEC3_ORIGIN` и 8 функций скелета
  дублируют его 1-в-1; остальное — новое.
- Дедуп алиасов `vec_t/vec2_t/vec4_t/quat_t/word/qboolean/matrix3x4/matrix4x4`
  с `types.rs` (там `vec2_t = [f32;2]` — согласованo с 2D-функциями здесь).
  `mplane_t` сверить с реальной из `com_model.h` (`typ/signbits` там `byte`).
- `Matrix3x4_*`/`Matrix4x4_*` (26 функций) — W0-B014 (`matrixlib.c`); здесь только
  объявления из заголовка + identity + copy/load_identity макросы.
- `SinCosFastVector*`/`SinFastVector3`: если кому-то нужна бит-в-бит SIMD-аппроксимация
  `sincos_ps` — портировать `sse_mathfun.h`/`neon_mathfun.h` отдельно (свои батчи по inventory).
- `qboolean` в сигнатурах — `bool` (как в `types.rs`); на FFI-границе мапить явно.

## DEDUP wave1C

Добавлен `xtypes = { path = "../../xash3d-rs/xtypes" }` в `[dependencies]` (`Cargo.toml`).

### Replaced (7) — заменены одним `pub use xtypes::{quat_t, Vec3, vec_t, vec2_t, vec3_t, vec4_t, word};`

- `vec_t` — `f32`, идентичен канону.
- `vec2_t` — `[f32; 2]`, идентичен канону.
- `vec4_t` — `[f32; 4]`, идентичен канону.
- `quat_t` — `[f32; 4]`, идентичен канону.
- `word` — `u16`, идентичен канону.
- `Vec3` — локальная struct-определение (`{x,y,z}`, `new`, обе `From`, `Index`/`IndexMut`) удалена; используются canon `Vec3::{new, ZERO, from_array, to_array}`, `From<[f32;3]>`/`From<Vec3> for [f32;3]`, `Index`/`IndexMut`. Локальных inherent-impl сверх канона не было.
- `vec3_t` — canon `pub type vec3_t = Vec3`.

`VEC3_ORIGIN` оставлен локально (`pub const VEC3_ORIGIN: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };`, теперь на canon `Vec3`).

### Kept (3) + reason

- `qboolean = bool` — KEPT: canon `qboolean` это `#[repr(C)] enum {False=0, True=1}`; локальные вызовы/тесты (`nearest_pow(value, round_down: qboolean)`, `nearest_pow(0, false)` и т.п.) используют `bool`-литералы `true`/`false` и `if round_down && ...` — замена на enum сломала бы сигнатуру/тесты (правило «qboolean bool/i32 → KEEP local»).
- `matrix3x4 = [[vec_t; 4]; 3]` — KEPT: canon `matrix3x4 = [f32; 12]` (flat) не идентичен локальному nested `[[f32; 4]; 3]`; локальные `MATRIX3X4_IDENTITY`/`matrix3x4_load_identity()[0] == [1.0, 0.0, 0.0, 0.0]` (строка-массив) зависят от nested-shape.
- `matrix4x4 = [[vec_t; 4]; 4]` — KEPT: canon `matrix4x4 = [f32; 16]` (flat) не идентичен локальному nested `[[f32; 4]; 4]`, та же причина (`MATRIX4X4_IDENTITY`, тесты индексируют строки массивами).

Примечание: `mplane_t` оставлен локально — в каноне `xtypes` такого типа нет (не кандидат на дедуп).

### Counts (verbatim)

- Replaced: 7 (`vec_t`, `vec2_t`, `vec4_t`, `quat_t`, `word`, `Vec3`, `vec3_t`)
- Kept: 3 (`qboolean`, `matrix3x4`, `matrix4x4`) + `mplane_t` (нет в каноне)
- Tests: `cargo test` (с `CARGO_TARGET_DIR=/tmp/opencode/dedup-W0-B013`) — `26 passed; 0 failed; 0 ignored` (unit), `0 passed; 0 failed` (doc-tests). Совпадает с исходными 26/0.
- Очищено: локальные `target/` и `Cargo.lock` удалены.
