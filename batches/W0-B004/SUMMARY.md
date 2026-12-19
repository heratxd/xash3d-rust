# W0-B004 — `common/mathlib.h` → Rust (standalone crate `w0_b004`)

SUMMARY.md отсутствовал — создан в FIX PASS.

## FIX PASS (центральный лог: 15 passed / 1 failed)

Падение: `tests::vector_angles_cases` —
`got Vec3 { x: 340.0, y: 70.0, z: 0.0 } expected approx Vec3 { x: 20.0, y: 70.0, z: 0.0 }`.

**Вердикт: тест противоречит C, код не трогался.**

- C `engine/common/mathlib.c:325-327` `AngleVectors`:
  `forward = (cp*cy, cp*sy, -sp)` — т.е. `forward.z = -sin(pitch)`.
- C `engine/common/mathlib.c:374-379` `VectorAngles`:
  `pitch = atan2(forward[2], tmp)*180/M_PI; if (pitch < 0) pitch += 360;`
  `VectorSet(angles, pitch, yaw, 0)`.
- Rust `vector_angles` (`src/lib.rs`) повторяет это дословно, включая
  fast-case `x==y==0` → pitch 90/270 и NULL-forward → clear.

Следствие: пара AngleVectors→VectorAngles **не обратна** при `pitch != 0`:
pitch 20° → `forward.z = -sin(20°)` → `atan2(-0.342, tmp) = -20°` → `+360 = 340°`.
Yaw при этом круг проходит (70° → 70°).

Правка теста (`vector_angles_cases`): ожидание round-trip
`(20,70,0) -> (20,70,0)` заменено на C-факт `(20,70,0) -> (340,70,0)`;
добавлен истинный round-trip при pitch==0: `(0,70,0) -> (0,70,0)`.
Продакшн-код не менялся.

Проверка: `cargo test` — **16 passed, 0 failed, 0 ignored**
(doc-tests: 0). Было: 15 passed / 1 failed.

## DEDUP wave1

- Добавлено в `Cargo.toml`: `xtypes = { path = "../../xash3d-rs/xtypes" }`.
- Заменены на `pub use xtypes::{vec_t, vec2_t, Vec3, vec3_t, vec4_t};`
  (identical shape: `vec_t=f32`, `vec2_t=[f32;2]`, `vec4_t=[f32;4]`,
  `Vec3{x,y,z:f32}` repr(C), `vec3_t = Vec3`): локальные `vec_t`, `vec2_t`,
  `vec4_t`, `Vec3`, `vec3_t` удалены.
- Kept-local: нет (типы). Нюанс: канонический `Vec3` не имеет
  `new()`/`ZERO`/`From<[f32;3]>`/`Index` (orphan rule запрещает добавлять
  их к чужому типу downstream), поэтому внутренние ссылки переписаны на
  литералы `Vec3{x:..,y:..,z:..}` и компонентный доступ `.x/.y/.z`
  (бывшая индексация `angles[PITCH/YAW/ROLL]`, `start[i]`, `emins[t]`);
  эти вспомогательные impl'ы из публичного API убраны вместе с локальным типом.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/dedup-W0-B004 cargo test` —
  **16 passed, 0 failed, 0 ignored** (doc-tests: 0 passed).
