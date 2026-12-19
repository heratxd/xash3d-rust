# W1-B011 — `xash3d/common/entity_state.h` → Rust (standalone крейт `w1_b011`)

Исходник: `xash3d/common/entity_state.h` (186 строк). Крейт: `batches/W1-B011/`,
пакет `w1_b011`, edition 2021, ноль зависимостей. Тронут только этот каталог.

## API (19 публичных имён в `src/lib.rs`)

- **Константы (5):** `ENTITY_NORMAL = 1<<0`, `ENTITY_BEAM = 1<<1` (i32, из заголовка);
  `MAX_PHYSINFO_STRING = 256` (usize, из `pm_shared/pm_info.h` — dedup);
  `FALSE`/`TRUE` — варианты C enum `qboolean`.
- **Struct'ы (6, все `#[repr(C)]`, pub-поля в C-порядке, `Debug/Clone/Copy/PartialEq`,
  `Default` везде):**
  - `entity_state_t` — 340 B / align 4, 62 поля (включая PLAYER SPECIFIC и mod-поля);
  - `clientdata_t` — 476 B / align 4, 40 полей, `physinfo: [i8; 256]`;
  - `local_state_t` — 6448 B / align 4: `playerstate` + `client` + `weapondata: [weapon_data_t; 64]`;
  - `weapon_data_t` — 88 B / align 4, 22 поля (инлайн из `common/weaponinfo.h`, dedup);
  - `Vec3 {x,y,z: f32}` — 12 B / align 4, `const fn new` (локальный, dedup);
  - `color24 {r,g,b: byte}` — 3 B / align 1 (из `common/const.h`, dedup).
- **Enum (1):** `qboolean` — `#[repr(C)] False=0/True=1`, 4 B как C enum/`int`
  (не `bool`); `From<bool>`/`From<qboolean> for bool`.
- **Алиасы типов (7):** `byte=u8`, `vec_t=f32` (dedup, `xash3d_types.h`);
  `vec3_t = Vec3` (dedup); C-tag алиасы `entity_state_s`, `clientdata_s`,
  `local_state_s`, `weapon_data_s`.
- Ручной `Default` у `clientdata_t`/`local_state_t`: derived Default в std нет
  для массивов >32 (`[i8;256]`, `[weapon_data_t;64]`) — семантика та же, нули.

## NEEDS (интегратору)

- **Dedup:** локальные `Vec3`/`vec3_t`, `byte`, `vec_t`, `qboolean`, `color24`,
  `weapon_data_t`, `MAX_PHYSINFO_STRING` — все помечены `integrator: dedup` в коде.
  `vec3_t` в C это `vec_t[3]`; здесь по заданию struct `Vec3` — замаппить на скелетный Vec3.
- **qboolean:** здесь 4-байтный enum (точный C layout). Если в основном крейте принят
  `bool`-алиас (1 байт, как в W0-B001) — выбрать одну конвенцию размера при интеграции.
- `weapon_data_t` инлайнена целиком из `weaponinfo.h` (нужен честный размер для
  `weapondata[64]`); при наличии каноничного порта weaponinfo — заменить.
- `physinfo: [i8; 256]` — C `char` знаковый на x86 Linux; на таргетах с unsigned char
  может понадобиться `u8` (размер не меняется).
- Функций/логики в заголовке нет — только типы и две константы; выдумывать нечего.

## Проверка

- Размеры/offsets сверены компиляцией реальных C-заголовков (`cc -std=gnu17`, x86_64):
  entity_state_t 340 (origin@16, eflags@68, rendercolor@80, spectator@176, vuser4@328),
  clientdata_t 476 (physinfo@140, vuser4@464), weapon_data_t 88 (fuser4@84),
  local_state_t 6448 (client@340, weapondata@816), color24 3, qboolean 4.
- `cargo test`: **7 passed, 0 failed** (+ 0 doc-tests) — константы, размеры/align
  всех типов, ключевые `offset_of!`, Default = нули, мутация и tag-алиасы.

## DEDUP wave1

- Добавлено в `Cargo.toml`: `xtypes = { path = "../../xash3d-rs/xtypes" }`.
- Заменены на `pub use xtypes::{byte, vec_t, qboolean, Vec3, vec3_t};`
  (identical shape: `byte=u8`, `vec_t=f32`; `qboolean` repr(C) enum
  False=0/True=1, 4B; `Vec3{x,y,z:f32}` repr(C), `vec3_t = Vec3`):
  локальные `byte`, `vec_t`, `qboolean` (+`From<bool>`/`From<qboolean> for
  bool` — есть в xtypes), `Vec3`, `vec3_t` удалены. Константы `FALSE`/`TRUE`
  сохранены как алиасы `xtypes::QFALSE`/`QTRUE` (публичные имена без изменений).
- Kept-local: `color24` (struct) — reason: канонический xtypes
  `color24 = [u8; 3]` (массив) семантически отличается от локальной
  C-структуры `{byte r, g, b}`: код/тесты используют поля `.r/.g/.b` и
  struct literals, массив этого дать не может; размер/align те же (3/1),
  но форма другая — не форсилась.
- Нюанс: канонический `Vec3` не имеет `new()`; тестовые ссылки в
  `tests/api.rs` переписаны на литералы `Vec3{x:..,y:..,z:..}`.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B011 cargo test` —
  **7 passed, 0 failed, 0 ignored** (tests/api.rs; unit: 0 passed;
  doc-tests: 0 passed).
