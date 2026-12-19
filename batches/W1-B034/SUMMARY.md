# W1-B034 — `xash3d/common/weaponinfo.h` → Rust (standalone crate `w1_b034`)

## Файлы
- `Cargo.toml` — package `w1_b034`, edition 2021, zero deps.
- `src/lib.rs` — порт.
- `tests/weaponinfo.rs` — внешние тесты.
- `SUMMARY.md` — этот файл.

## API
- **1 структура `weapon_data_s` (`#[repr(C)]`)**, typedef-алиас
  **`weapon_data_t = weapon_data_s`** — все 22 поля в исходном порядке
  и с исходными именами/типами (`int`→`i32`, `float`→`f32`):
  `m_iId, m_iClip: i32`;
  `m_flNextPrimaryAttack, m_flNextSecondaryAttack, m_flTimeWeaponIdle: f32`;
  `m_fInReload, m_fInSpecialReload: i32`;
  `m_flNextReload, m_flPumpTime, m_fReloadTime: f32`;
  `m_fAimedDamage, m_fNextAimBonus: f32`;
  `m_fInZoom, m_iWeaponState: i32`;
  `iuser1..iuser4: i32`; `fuser1..fuser4: f32`.
  Выводы: `Debug, Default, Clone, Copy, PartialEq`.
- **1 `const fn new()`** — все поля нулевые (аналог `memset 0` в C).
- Констант, функций, макросов в C-заголовке нет — портировать нечего.
- Layout: `size_of = 88`, `align_of = 4`, паддинга нет (все поля 4-байтные),
  offsets 0,4,8,…,84 по порядку полей.

## NEEDS
- Нет. Зависимых типов в `weaponinfo.h` нет, локальные dedup-типы не нужны.
- Интегратору: только заменить алиас/структуру на общие определения
  основного крейта при слиянии (если такая структура уже есть там).

## Проверка
- `cargo test`: **5 passed, 0 failed** (0 unit, 0 doc-tests).
  Покрыто: layout (88/4), offsets всех 22 полей, `Default`/`new()` = нули,
  roundtrip всех полей, тождественность алиаса `weapon_data_t`.
