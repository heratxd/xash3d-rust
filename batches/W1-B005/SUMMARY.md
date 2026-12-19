# W1-B005 — `xash3d/common/com_model.h` → Rust (standalone crate `w1_b005`)

## Файлы
- `Cargo.toml` — package `w1_b005`, edition 2021, zero dependencies.
- `src/lib.rs` — порт (781 строка с тестами).
- `tests/smoke.rs` — интеграционный smoke-тест.
- `SUMMARY.md` — этот файл.

## API: 51 pub-элемент
- **12 `pub const`**: 9 из `com_model.h` (`STUDIO_RENDER=1`, `STUDIO_EVENTS=2`,
  `ZISCALE=32768.0f32`, `MIPLEVELS=4`, `VERTEXSIZE=7`, `MAXLIGHTMAPS=4`,
  `NUM_AMBIENTS=4`, `MAX_SCOREBOARDNAME=32`, `MAX_INFO_STRING=256`) +
  `MAX_MAP_HULLS=4` (bspfile.h) + `FALSE`/`TRUE` (варианты `qboolean`).
- **5 `pub type`**: `byte`, `vec_t`, `vec2_t`, `vec3_t`, `efrag_t` (=`efrag_s`).
- **4 `pub enum`** (`#[repr(C)]`, i32, 17 вариантов): `qboolean` (0/1, **4 байта** —
  не `bool`, иначе поплывут размеры), `modtype_t` (`mod_bad=-1` … `mod_studio=3`,
  `#[default]=mod_brush`=0 как C zero-init), `spriteframetype_t` (0/1/2),
  `resourcetype_t` (0..=6, из custom.h).
- **30 `pub struct`** (`#[repr(C)]`, порядок полей как в C): 23 из `com_model.h`
  (`mplane_t` … `msprite_t`, все указатели — `*mut T`, null в `Default`) +
  7 dep-структур ниже.
- Функциональных указателей в файле **нет** (проверено) — заглушки не нужны.

## Dep-типы (локально, минимально, `integrator: dedup`)
- `bspfile.h`: `MAX_MAP_HULLS`, `dmodel_t` (64 B), `dclipnode_t` (8 B) — точные раскладки.
- `custom.h`: `resourcetype_t`, `resource_t` (144 B), `customization_t` (192 B) —
  точные раскладки; `_resourceinfo_t`/`resourceinfo_t`, `RES_*`, `FCUST_*` не
  referenced в `com_model.h` — не портированы.
- `const.h`: `color24` (3 B, align 1). `xash3d_types.h`: `byte`/`vec_t`/`vec2_t`/
  `vec3_t`/`qboolean`.
- `cl_entity.h`: `efrag_s` портирован точно (4 указателя, 32 B) поверх opaque
  `cl_entity_s` (пустой стаб, только за указателем) — **placeholder**.
- Ручные `impl Default` для `model_t`/`player_info_t`/`resource_t`: массивы
  >32 эл. не реализуют `Default` через derive.
- Поле C `type` → `type_` (Rust keyword; ABI не затронут). `frames[1]` у
  `mspritegroup_t`/`msprite_t` — C flexible-array идиома, оставлено `[T; 1]`.
- Комментарий C «73 bytes per VBO vertex» устарел: фактическая раскладка `glvert_t` — 76 B.

## Тесты
`cargo test`: **6 passed** (5 unit в `src/lib.rs` + 1 integration в `tests/smoke.rs`).
Покрыто: значения констант/enum, размеры всех 28 ключевых структур и оффсеты
(`model_t`=544, `msurface_t`=128, `player_info_t`=600, `mextrasurf_t`=280 и т.д.),
zero/null `Default`.
**Сверка с настоящим C**: собран референс на gcc (`-std=gnu11`, прелюдия
`const.h`+`BIT`) — все размеры/align/оффсеты совпали 1-в-1 с Rust.

## NEEDS (интегратору)
- Dedup: `byte`/`vec_t`/`vec2_t`/`vec3_t`/`qboolean`/`color24` → types-модуль;
  `dmodel_t`/`dclipnode_t`/`MAX_MAP_HULLS` → bspfile-порт; `resource_t`/
  `customization_t`/`resourcetype_t` → custom.h-порт. Выбрать ОДНУ репрезентацию
  `qboolean` (здесь repr(C)-enum ради размеров; `bool`-алиас в др. батчах размеры меняет).
- `cl_entity_s` — opaque-заглушка: заменить на настоящий тип из `cl_entity.h`
  (раскладка `efrag_s` уже точная, менять нечего).
- Если в скелете `vec3_t` = struct `Vec3`, а не `[f32; 3]` — маппить поля при слиянии
  (здесь C-определение `[f32; 3]`, размеры те же).
- Сырые `*mut`-цепочки (`texturechain`, `pdecals`, `mirrorchain`…) — owning-модуль
  решает safe API; порт только фиксирует C-раскладку.

## DEDUP wave1

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`).

- **Заменено (6 имён)**: `byte`, `vec_t`, `vec2_t`, `qboolean` — тождественны канону (тот же 4-байтный `#[repr(C)]`-enum `False=0`/`True=1`, те же `From`-impl'ы); локальный enum и его `From`-impl'ы удалены. `FALSE`/`TRUE` — канонические `QFALSE`/`QTRUE` под исходными именами (`pub use xtypes::{QFALSE as FALSE, QTRUE as TRUE}`).
- **Оставлено локально (2)**: `vec3_t` (C-массив `[vec_t; 3]` против канонического struct `Vec3{x,y,z}`); `color24` (именованная struct `{r,g,b}` против плоского `[u8; 3]` канона).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B005 cargo test`): lib `test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`, интеграционный `tests/smoke.rs`: `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`.
