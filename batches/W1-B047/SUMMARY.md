# W1-B047 — SUMMARY (сгенерирован оркестратором)

PASS 1 порт готов; центральный cargo test (BATCH_TEST_REPORT.md): PASS.

Порт `xash3d/engine/common/pm_trace.c` (647 строк) — pmove player trace.  Что портировано дословно (f32, порядок операций как в C-макросах mathlib.h): box-hull (`PM_InitBoxHull`/`PM_HullForBox`/`Pmove_Init`), `PM_HullPointContents`, выбор BSP-hull с liquid-override и offset (`PM_HullForBsp`), рекурсивный трейс по клип-дереву (`PM_RecursiveHullCheck`, включая `DIST_EPSILON`-сдвиг кроспоинта и откат

## API
- функций (pub fn): 27 — add, check_angles, dot, empty, hull_for_box, hull_for_bsp, hull_for_studio, hull_point_contents, init_box_hull, is_null, lerp, mat4_create_from_entity, mat4_invert_simple, mat4_transform_positive_plane, mat4_vector_itransform, negated, new, plane_diff, player_max, player_min, player_trace_ext, pmove_init, recursive_hull_check, scale, sub, test_player_position, world_transform_aabb
- типов (pub struct/enum/trait/type): 12 — BspModel, ClipNode, Hull, MPlane, Mat4, PhysEnt, PlayerMove, PmPlane, PmTrace, PmWorld, StudioModel, Vec3
- констант (pub const): 26

NEEDS: dedup локальных типов с skeleton crate при интеграции (помечены в коде).

## DEDUP wave1F

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`).

- **Заменено (1 имя)**: `Vec3` — тождествен канону (`Vec3{x,y,z: f32}` `#[repr(C)]`, `const fn new`/`const ZERO`/`Index`/`IndexMut` есть у канона; `vec3_t` локально не определялся); локальные struct и `Index`/`IndexMut` impl'ы удалены → `pub use xtypes::Vec3;`. Прочих канонических типов не было (`qboolean` как тип не определён — поля `PmTrace` суть `bool`; `byte`/`vec_t`/`string_t` отсутствуют).
- **Оставлено локально (1 тип + 1 trait)**: `Mat4` — tuple-struct `Mat4(pub [[f32; 4]; 4])`, вложенная матрица (индексация `m.0[i][j]` по всему файлу) против плоского канонического `matrix4x4 = [f32; 16]` (имя `Mat4` в каноне отсутствует). Vec3-impls сверх канона сохранены как `pub trait Vec3Ext` (7 методов: `dot`, `sub`, `add`, `scale`, `negated`, `lerp`, `is_null` — C-макросы mathlib.h; inherent-impl на канонический чужой тип в этом крейте невозможен, вызовы `.dot()`/`.sub()`/… внутри файла и через glob-импорт трейта работают как раньше).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B047 cargo test`): lib 0, интеграционный `tests/api.rs`: `test result: ok. 29 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`, doc-tests 0 — итого **29 passed, 0 failed**. `target/` и `Cargo.lock` в батче удалены.
