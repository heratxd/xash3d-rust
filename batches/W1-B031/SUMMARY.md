# W1-B031 — `xash3d/common/triangleapi.h` → Rust (crate `w1_b031`)

## Файлы
- `Cargo.toml` — package `w1_b031`, edition 2021, ноль зависимостей.
- `src/lib.rs` — порт модуля.
- `tests/api.rs` — интеграционные тесты (6 тестов).
- `SUMMARY.md` — этот файл.

## API
Оригинал (62 строки): enum `TRICULLSTYLE`, 9 `#define` и одна таблица
колбэков `triangleapi_s` / `triangleapi_t`. Перенесено полностью,
порядок полей и сигнатуры — точно как в C.

- Константы (9, `pub const …: c_int`): `TRI_API_VERSION`=1,
  `TRI_TRIANGLES`=0, `TRI_TRIANGLE_FAN`=1, `TRI_QUADS`=2, `TRI_POLYGON`=3,
  `TRI_LINES`=4, `TRI_TRIANGLE_STRIP`=5, `TRI_QUAD_STRIP`=6,
  `TRI_POINTS`=7 (Xash3D added).
- Enum (2 варианта): `TRICULLSTYLE` — `#[repr(i32)]` (C-enum = `int`,
  размер 4 байта): `TRI_FRONT`=0, `TRI_NONE`=1; плоские константы
  `TRI_FRONT`/`TRI_NONE`, `ALL`, `as_c_int()`, `From`/`TryFrom<c_int>`
  (валидны только 0/1), `Default` = `TRI_FRONT`.
- Структура (1): `#[repr(C)] triangleapi_t` (+ tagname-alias
  `triangleapi_s`): `version: c_int` + **19** полей-колбэков
  `RenderMode`, `Begin`, `End`, `Color4f`, `Color4ub`, `TexCoord2f`,
  `Vertex3fv`, `Vertex3f`, `Brightness`, `CullFace`, `SpriteTexture`,
  `WorldToScreen`, `Fog`, `ScreenToWorld`, `GetMatrix`, `BoxInPVS`,
  `LightAtPoint`, `Color4fRendermode`, `FogParams` — все
  `Option<unsafe extern "C" fn(…)>` с C-именами полей.

Маппинг типов: `int`→`c_int`, `float`→`c_float`,
`unsigned char`→`c_uchar`, `float *`→`*mut c_float` (в C не `const`),
`float flFogColor[3]` в сигнатуре указателя распадается в `*mut c_float`.
SAFETY-контракт (проверка `Some` перед вызовом, валидность/не-null
`float *` на время вызова, только валидные варианты `TRICULLSTYLE`)
описан в crate-level doc.

## Placeholders (dedup)
- `model_s` (и alias `model_t`) — локальная opaque-заглушка
  `#[repr(C)] struct { _private: [u8; 0] }`, помечена `integrator: dedup`:
  в оригинале нужна только за указателем в `SpriteTexture`;
  полное определение живёт в `xash3d/common/com_model.h` (`model_t`).
  Других dep-типов нет.

## Тесты
`cargo test`: **6 passed, 0 failed** (0 unit, 6 интеграционных, 0 doc).
Покрытие: значения 9 констант; дискриминанты/конверсии `TRICULLSTYLE`
(размер enum = размер `c_int`); layout (`offset_of` по всем 19 полям,
шаг = размеру указателя, итого 160 байт на 64-bit); `Default` — все
колбэки `None`; установка фейковой таблицы и вызовы всех колбэков с
проверкой эффектов/возвратов (`WorldToScreen`→1 при z-clip,
`SpriteTexture`, `BoxInPVS`, запись через `Vertex3fv`/`GetMatrix`/
`LightAtPoint`); нулевой размер opaque `model_s`. Полнота сверена
скриптом с C: 9/9 define, 19/19 колбэков, оба variant'а enum.

## NEEDS
none
