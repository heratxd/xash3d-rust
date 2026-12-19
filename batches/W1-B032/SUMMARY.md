# W1-B032 — usercmd.h

Порт `xash3d/common/usercmd.h` (39 строк) в standalone-крейт `w1_b032`
(edition 2021, zero deps): `src/lib.rs` + inline-тесты.

## API

- `Vec3 { x, y, z: f32 }` — `#[repr(C)]`, локальный (помечен **dedup**);
  `Vec3::new(x, y, z)`, `Default` = нули.
- `pub type vec3_t = Vec3;` — C: `typedef vec_t vec3_t[3]` (`vec_t`=`float`).
- `pub struct usercmd_s` / `pub type usercmd_t = usercmd_s` — `#[repr(C)]`,
  поля точно по C (порядок/типы): `lerp_msec: i16`, `msec: u8`,
  `viewangles: Vec3`, `forwardmove/sidemove/upmove: f32`,
  `lightlevel: u8`, `buttons: u16`, `impulse: u8`, `weaponselect: u8`,
  `impact_index: i32`, `impact_position: Vec3`.
  `derive(Default)` — нулевая семантика (все поля 0).
- Раскладка: size = 52, align = 4; смещения полей сверены `offset_of!`
  (паддинги C после `msec`, `lightlevel`, `weaponselect` — в Rust их даёт сам `repr(C)`).

## NEEDS

- **dedup**: `Vec3`/`vec3_t` локальные — при интеграции заменить общим типом основного крейта.
- Больше ничего: констант, функций, макросов и внешних типов в исходнике нет.

## DEDUP wave1E

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`).

- **Заменено (2 имени)**: `Vec3`, `vec3_t` — тождественны канону (`Vec3{x,y,z: f32}` `#[repr(C)]`, `vec3_t = Vec3`, `const fn new` есть у канона); локальные struct/impl/алиас удалены → `pub use xtypes::{Vec3, vec3_t};`. Полей-байт в файле нет (поля — примитивы), прочих канонических типов не было.
- **Оставлено локально**: нет.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B032 cargo test`): lib `test result: ok. 3 passed; 0 failed`, doc-tests 0 — итого **3 passed, 0 failed**.
