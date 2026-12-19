# W0-B014 — порт `xash3d/engine/common/matrixlib.c`

Источник: `matrixlib.c` (811 строк). Файла `matrixlib.h` нет — прототипы в
`engine/common/mathlib.h:178-217`, типы `matrix3x4[3][4]` / `matrix4x4[4][4]`
в `common/xash3d_types.h:13-14`. Тронуто только `batches/W0-B014/`.
Крейт: `w0_b014`, edition 2021, zero deps, без `unsafe`, `cargo test` — 16/16.

## Раскладка (зеркально C, задокументировано в lib.rs)

- `Matrix3x4 = [[f32; 4]; 3]` — те же 12 подряд `f32`, row-major,
  `flat[r*4+c] == m[r][c]`; плоский алиас `Matrix3x4Flat = [f32; 12]`
  (+ `matrix3x4_to_flat/from_flat`). Столбец 3 — origin.
- `Matrix4x4 = [[f32; 4]; 4]` — 16 `f32`, `Matrix4x4Flat = [f32; 16]`, строка 3 `[0,0,0,1]`.
- `Vec3 { x, y, z }` — локальный struct вместо `vec3_t[3]` (+ `From<[f32;3]>`,
  `to_array`, индексация); `Vec4 = [f32; 4]` — кватернион `[x,y,z,w]`.
- Углы entity: `[pitch, yaw, roll]` = `Vec3.x/y/z` (`PITCH/YAW/ROLL` константы).
- Порядок строк C: 0 = forward/pitch, 1 = right/yaw, 2 = up/roll.

## API: все 26 функций C портированы (11 × 3x4 + 15 × 4x4)

Основные версии возвращают значение; для каждой C-функции с out-параметром
есть `_out` в C-стиле (`&mut` out первым). Итого 56 публичных fn верхнего
уровня = 26 основных + 22 `_out` + 8 хелперов (4 flat-конвертера + макросы
`LoadIdentity/Copy` из mathlib.h ×2 размера). Плюс 2 константы identity
(+ C-имена-алиасы) и 3 метода `Vec3`.

| C (3x4, 11) | Rust |
|---|---|
| `Matrix3x4_VectorTransform` | `matrix3x4_vector_transform` (+ `_out`) |
| `Matrix3x4_VectorITransform` | `matrix3x4_vector_itransform` (+ `_out`) |
| `Matrix3x4_VectorRotate` | `matrix3x4_vector_rotate` (+ `_out`) |
| `Matrix3x4_VectorIRotate` | `matrix3x4_vector_irotate` (+ `_out`) |
| `Matrix3x4_ConcatTransforms` | `matrix3x4_concat_transforms` (+ `_out`) |
| `Matrix3x4_SetOrigin` | `matrix3x4_set_origin(&mut …)` |
| `Matrix3x4_OriginFromMatrix` | `matrix3x4_origin_from_matrix -> Vec3` |
| `Matrix3x4_FromOriginQuat` | `matrix3x4_from_origin_quat` (+ `_out`) |
| `Matrix3x4_CreateFromEntity` | `matrix3x4_create_from_entity` (+ `_out`) |
| `Matrix3x4_TransformPositivePlane` | `matrix3x4_transform_positive_plane -> (Vec3, f32)` (+ `_out`) |
| `Matrix3x4_Invert_Simple` | `matrix3x4_invert_simple` (+ `_out`) |

| C (4x4, 15) | Rust |
|---|---|
| `Matrix4x4_VectorTransform/VectorITransform/VectorRotate/VectorIRotate` | аналоги 3x4 |
| `Matrix4x4_ConcatTransforms` | `matrix4x4_concat_transforms` (+ `_out`) |
| `Matrix4x4_SetOrigin` / `OriginFromMatrix` | `matrix4x4_set_origin` / `matrix4x4_origin_from_matrix` |
| `Matrix4x4_FromOriginQuat` | `matrix4x4_from_origin_quat` (+ `_out`) |
| `Matrix4x4_CreateFromEntity` | `matrix4x4_create_from_entity` (+ `_out`) |
| `Matrix4x4_ConvertToEntity` | `matrix4x4_convert_to_entity -> (angles, origin)` (+ `_out`) |
| `Matrix4x4_TransformPositivePlane` | `matrix4x4_transform_positive_plane` (+ `_out`) |
| `Matrix4x4_TransformStandardPlane` | `matrix4x4_transform_standard_plane` (+ `_out`) |
| `Matrix4x4_Invert_Simple` | `matrix4x4_invert_simple` (+ `_out`) |
| `Matrix4x4_Transpose` | `matrix4x4_transpose` (+ `_out`) |
| `Matrix4x4_Invert_Full -> qboolean` | `matrix4x4_invert_full -> Option` / `_out -> bool` |

Константы: `MATRIX3X4_IDENTITY`, `MATRIX4X4_IDENTITY` (+ `matrix3x4_identity`,
`matrix4x4_identity`), `M_PI_F`, `M_PI2_F`.

## Семантика / отклонения

- Арифметика — дословно C по `f32`, включая порядок слагаемых/умножений,
  `0.0f32` без `* scale` там, где так в C (`CreateFromEntity`), и ветвление
  по `angles[ROLL] != 0 else if PITCH else if YAW`.
- `SinCos` (`sincosf`/`sinf`+`cosf` в mathlib.c) → `f32::sin_cos`;
  `angle = deg * (M_PI2_F / 360.0)` как в C. Векторная ветка
  `XASH_VECTORIZE_SINCOS` (`sincos_ps`) заменена тем же точным sin_cos —
  не бит-в-бит с аппроксимацией SSE (см. NEEDS).
- `RAD2DEG` → `x * (180.0f32 / M_PI_F)`, `atan2/sqrt` — f32.
- `Invert_Simple` — только uniform scale, по строке 0, без sqrt (как C).
  `VectorITransform` не делит на scale (только `R^T*(v-origin)`) — как в C.
- `Invert_Full` — побайтно та же схема Гаусса с частичным пивотом в том же
  порядке сравнений (`swap` строк вместо указателей), условные `if (s)` на
  колонках 4..8 сохранены. На сингулярной матрице — `None`/`false`, `_out`
  на false out не трогает (в C содержимое не определено).
- `Matrix4x4_ConcatTransforms`: C не пишет строку 3 → возвращаемая версия
  даёт нулевую строку 3, `_out` сохраняет прежнюю.
- `_out`-версии alias-safe (считают во временный результат); в C алиасинг
  out==in для части функций портил бы результат.
- Только-4x4 в C: `ConvertToEntity`, `TransformStandardPlane`, `Transpose`,
  `Invert_Full` — 3x4-аналогов не выдумывал. Только-3x4 особенности нет
  (кроме отсутствия Standard/Convert/Transpose/Full).

## NEEDS

- Бит-в-бит ветка `XASH_VECTORIZE_SINCOS` (`SinCosFastVector2/3`, `sincos_ps`
  из `mathlib.c:203-255`) не портирована — нужен аппроксимирующий sincos_ps,
  если потребуется точное совпадение с SSE-сборкой; сейчас точная ветка.
- Внешних зависимостей от движка нет: нужен только тип `Vec3` (локальный).
  Интеграция с `mathlib` движка (`SinCos`, `qboolean`) — на вызывающей стороне.

## Тесты (16, `tests/matrixlib.rs`, все green)

Identity-константы/flat-раскладка/размеры; `Vec3` basics; identity transform
и `_out`; scale+translate известные векторы (вкл. что ITransform не делит
на scale); yaw90 известные векторы; concat с identity и композиция
`transform(concat(a,b),p) == transform(a, transform(b,p))` обоих размеров;
SetOrigin/OriginFromMatrix; FromOriginQuat (identity и rotZ90);
CreateFromEntity все 4 ветки (ноль/pitch/yaw/roll); Invert_Simple известные
значения + roundtrip; плоскости Positive/Standard с известными dist;
ConvertToEntity (yaw90, identity, gimbal-ветка pitch90 + круг);
Transpose 1..16 и двойное транспонирование; Invert_Full (identity, diag,
перестановка с пивотом, `M*M⁻¹=I` на общем случае, сингулярные → None).
## DEDUP wave1C

Добавлен `xtypes = { path = "../../xash3d-rs/xtypes" }` в `[dependencies]` (`Cargo.toml`); в crate-doc «zero deps» заменено на «зависимость только xtypes».

### Replaced (1) — заменён одним `pub use xtypes::{Vec3};`

- `Vec3` — локальные struct `{x,y,z}` + inherent `new`/`from_array`/`to_array` + обе `From` + `Index`/`IndexMut` удалены; используются canon `Vec3::{new, ZERO, from_array, to_array}`, `From<[f32; 3]>`/`From<Vec3> for [f32; 3]`, `Index`/`IndexMut`. Локальных inherent-impl сверх канона не было (`ZERO` локально отсутствовал — добавлен каноном; локальные `from_array`/`to_array` были `const fn`, у канона — обычные `fn`, все вызовы в крейте/тестах не в const-контексте). Импорт `std::ops::{Index, IndexMut}` удалён за ненадобностью.

### Kept (5) + reason

- `Matrix3x4 = [[f32; 4]; 3]` — KEPT: canon `matrix3x4 = [f32; 12]` (flat) не идентичен локальному nested `[[f32; 4]; 3]`; локальная арифметика индексирует `m[r][c]` строками.
- `Matrix4x4 = [[f32; 4]; 4]` — KEPT: canon `matrix4x4 = [f32; 16]` (flat) против nested `[[f32; 4]; 4]`, та же причина.
- `Vec4 = [f32; 4]` — KEPT: имя не совпадает с каноном `vec4_t` (exact-name dedup неприменим; публичное имя `Vec4` в сигнатурах `*_from_origin_quat` сохранено).
- `Matrix3x4Flat = [f32; 12]` — KEPT: имя не совпадает с canon `matrix3x4`; плоский алиас привязан к nested `Matrix3x4` (`matrix3x4_to_flat`/`matrix3x4_from_flat`), canon-имя рядом с nested-дублем не вводилось.
- `Matrix4x4Flat = [f32; 16]` — KEPT: то же (flat-конверсии к nested `Matrix4x4`).

### Counts (verbatim)

- Replaced: 1 (`Vec3`)
- Kept: 5 (`Matrix3x4`, `Matrix4x4`, `Vec4`, `Matrix3x4Flat`, `Matrix4x4Flat`)
- Tests: `cargo test` (с `CARGO_TARGET_DIR=/tmp/opencode/dedup-W0-B014`) — `0 passed; 0 failed; 0 ignored` (unit), `16 passed; 0 failed; 0 ignored` (integration, `tests/matrixlib.rs`), `0 passed; 0 failed` (doc-tests). Совпадает с исходными 16/0.
- Очищено: локальные `target/` и `Cargo.lock` удалены.
