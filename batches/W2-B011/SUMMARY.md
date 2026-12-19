# W2-B011 — `xash3d/engine/studio.h` → Rust (standalone крейт `w2_b011`)

Исходник: `xash3d/engine/studio.h` (370 строк). Крейт: `batches/W2-B011/`,
пакет `w2_b011`, edition 2021, ноль зависимостей. Тронут только этот каталог.

## API (`src/lib.rs`, 598 строк)

- **Константы (64, все `#define` из заголовка; enum'ов в файле нет):**
  - заголовок: `STUDIO_VERSION=10`, `IDSTUDIOHEADER=0x54534449` ("IDST"),
    `IDSEQGRPHEADER=0x51534449` ("IDSQ");
  - лимиты (16): `MAXSTUDIOTRIANGLES`…`MAXSTUDIOATTACHMENTS`;
  - client-флаги (10): `STUDIO_ROCKET`…`STUDIO_TRACE_HITBOX`;
  - NF-флаги (11, тип `u32` — поле `mstudiotexture_t.flags` в C `unsigned int`):
    `STUDIO_NF_FLATSHADE`…`STUDIO_NF_UV_COORDS` (`1u32<<31`);
  - motion-флаги (17): `STUDIO_X`…`STUDIO_AZR`, `STUDIO_TYPES=0x7FFF`, `STUDIO_RLOOP`;
  - `STUDIO_MOUTH=4`; sequence-флаги: `STUDIO_LOOPING`, `STUDIO_STATIC`;
    bone-флаги: `STUDIO_HAS_NORMALS/_VERTICES/BBOX/CHROME`.
- **Struct'ы/union из `studio.h` (16 struct + 1 union, все `#[repr(C)]`,
  pub-поля в C-порядке с теми же именами, `Debug/Clone/Copy/PartialEq`,
  `Default` везде):**
  `studiohdr_t` (244 B, align 4), `studioseqhdr_t` (76), `mstudiobone_t` (112),
  `mstudiobonecontroller_t` (24), `mstudiobbox_t` (32), `cache_user_t`
  (размер указателя), `mstudioseqgroup_t` (104 на 64 и 32 бит),
  `mstudioseqdesc_t` (176), `mstudiopivot_t` (20), `mstudioattachment_t` (88),
  `mstudioanim_t` (12, align 2), `mstudiobodyparts_t` (76),
  `mstudiotexture_t` (80), `mstudiomodel_t` (112), `mstudiomesh_t` (20),
  `mstudiotrivert_t` (8, align 2), union `mstudioanimvalue_t` (2, align 2;
  чтение полей — `unsafe`, как C union).
- **Dep-инлайн (помечены `integrator: dedup`):**
  - `Vec3 {x,y,z: f32}` (12 B) + алиас `vec3_t = Vec3`, `byte = u8`,
    `vec_t = f32`, `matrix3x4 = [f32; 12]` (48 B; в этом заголовке не
    используется) — из `common/xash3d_types.h`;
  - `mstudioevent_t` (76 B) — из `common/studio_event.h`, подключаемого в
    `studio.h` через `#include "studio_event.h"` (точка вставки сохранена);
  - `mstudioanimvalue_num_t` — имя для анонимного вложенного struct'а
    `num` в C-union (в C отдельного имени нет);
  - C-тег алиасы: `cache_user_s = cache_user_t`, `mstudiotex_s = mstudiotexture_t`.
- **Нюансы порта:**
  - C-поле `type` (4 места) — `r#type` (ключевое слово Rust, имя сохранено);
  - `char[64]/[32]` → `[i8; N]` (`char` знаковый на x86 Linux);
  - `mstudioseqgroup_t.data`: в C под `#if !defined XASH_64BIT` — здесь
    `#[cfg(target_pointer_width = "32")]` (104 B и на 64, и на 32 битах);
  - ручной `Default` (через `mem::zeroed`, все поля POD) у 7 struct'ов с
    `[i8; 64]`: derived Default в std нет для массивов >32.

## NEEDS (интегратору)

- **Dedup:** локальные `Vec3`/`vec3_t`, `byte`, `vec_t`, `matrix3x4` — заменить
  на скелетные типы с теми же именами (layout идентичен: 12/1/4/48 байт).
- **Dedup:** `mstudioevent_t` инлайнен из `common/studio_event.h` — если есть
  отдельный батч на этот файл, убрать локальное определение.
- **Dedup:** `cache_user_t` (указатель `*mut c_void`) — при наличии скелетного
  `cache_user_t` заменить; размер/align = размер указателя на обеих платформах.
- `mstudioseqgroup_t`: cfg по `target_pointer_width` вместо C-макроса
  `XASH_64BIT`; разойдётся только при 32-битной сборке с определённым
  `XASH_64BIT` (на практике макрос соответствует именно разрядности нейтива).

## Проверка

- `cargo test` зелёный: 6 тестов (`tests/api.rs`) — константы, размеры всех
  struct'ов, ~90 offset'ов, union-алиасинг, Default/mutation smoke, тег-алиасы.
- Сверка с настоящим C: `cc -std=c11` по оригинальному `studio.h`
  (`-DXASH_64BIT`, `vec3_t`/`byte` префиксом) — все 18 размеров/align и
  ключевые offset'ы совпали 1-в-1 с Rust (incl. `mstudioattachment_t` = 88,
  `mstudioseqgroup_t` = 104/align 8 на x86_64).

## DEDUP wave1F

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`).

- **Заменено (5 имён)**: `byte`, `vec_t`, `Vec3`, `vec3_t`, `matrix3x4` — тождественны канону (`byte = u8`, `vec_t = f32`, канонический `Vec3{x,y,z: f32}` `#[repr(C)]` 12 B с `const fn new`/`ZERO` — лишних inherent-impl сверх канона не было, `vec3_t = Vec3`, `matrix3x4 = [f32; 12]` flat — тот же contiguous layout, 48 B); локальные определения/impl удалены → single `pub use xtypes::{byte, matrix3x4, vec3_t, vec_t, Vec3};`.
- **Оставлено локально по канону**: ничего (0). (Студийные struct'ы/`mstudioevent_t`/`cache_user_t` в `xtypes` отсутствуют — не тронуты.)
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W2-B011 cargo test`): lib 0, интеграционный `tests/api.rs`: `test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`, doc-tests 0 — итого **6 passed, 0 failed**. `target/` и `Cargo.lock` в батче удалены.
