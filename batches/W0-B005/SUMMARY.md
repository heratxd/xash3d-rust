# W0-B005 — `xash3d/common/netadr.h` → Rust (standalone crate `w0_b005`)

Источник: `xash3d/common/netadr.h` (37 строк, leaf, без зависимостей).
Крейт: `batches/W0-B005/`, package `w0_b005`, edition 2021, zero deps, no `unsafe`.

## API (`src/lib.rs`)

Всего публичных типов: **2** (1 enum + 1 struct), 6 вариантов, 4 поля.

- `netadrtype_t` — `#[repr(C)]` fieldless enum, значения как в C:
  `NA_UNUSED = 0` (`#[default]`), `NA_LOOPBACK = 1`, `NA_BROADCAST = 2`,
  `NA_IP = 3`, `NA_IPX = 4`, `NA_BROADCAST_IPX = 5`.
- `netadr_t` — `#[repr(C)]` struct, порядок и типы полей как в C:
  - `pub r#type: netadrtype_t` — C `netadrtype_t type;` (`type` — ключевое
    слово Rust, поэтому raw identifier; имя поля ровно `type`)
  - `pub ip: [u8; 4]` — C `unsigned char ip[4];`
  - `pub ipx: [u8; 10]` — C `unsigned char ipx[10];`
  - `pub port: u16` — C `unsigned short port;`
- Derives: `Debug, Default, Clone, Copy, PartialEq, Eq, Hash` у обоих типов
  (`Default` = занулённая C-структура: `NA_UNUSED` + нули).

Layout совпадает с C (сверено с gcc, Linux x86_64):
`size_of::<netadrtype_t>() == 4`, `size_of::<netadr_t>() == 20`,
`align == 4`, offsets: `type` 0, `ip` 4, `ipx` 8, `port` 18.

Inline-хелперов в заголовке **нет** (compare/parse живут не здесь, а в
`network.c` / интерфейсе `net_api.h`) — портировать нечего, ничего не выдумано.

## Tests

`cargo test`: **4 passed, 0 failed** (0 doc-tests). Проверены: дискриминанты
enum (0..=5), C-layout (size/align/`offset_of!` всех полей), конструирование
и доступ к полям, `Default` = zeroed `NA_UNUSED`.

## NEEDS

- Поле `type` в Rust пишется как `r#type` (доступ: `adr.r#type`); если
  скелетный крейт предпочитает другое имя (`type_`/`ty`), интегратору
  переименовать в одном месте — layout и порядок полей не меняются.
- C-тег `struct netadr_s` отдельным типом не портирован (в C это тот же тип,
  что `netadr_t`); при необходимости интегратор добавляет
  `pub type netadr_s = netadr_t;`.
- Других NEEDS нет: заголовок самодостаточен, зависимостей нет, дублей в
  скелете не найдено.

## DEDUP wave1

- Добавлено в `Cargo.toml`: `xtypes = { path = "../../xash3d-rs/xtypes" }`
  (в пустую секцию `[dependencies]`).
- Заменены: ничего — локальных определений `byte`/`word`/`uint`/`vec_t`/
  `qboolean`/`Vec3`/`vec3_t`/`vec2_t`/`vec4_t`/`rgba_t`/`color24`/`sound_t`/
  `integer64`/`longtime_t`/`string_t`/`int*_t`/`uint*_t` в крейтете нет
  (поля `ip`/`ipx`/`port` были сразу как `[u8; 4]`/`[u8; 10]`/`u16`),
  поэтому `pub use xtypes::...` не добавлен (ре-экспортировать нечего).
- Kept-local: ничего (локальных базовых типов для замены не было).
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/dedup-W0-B005 cargo test` —
  **4 passed, 0 failed, 0 ignored** (doc-tests: 0 passed).
