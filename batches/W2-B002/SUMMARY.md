# W2-B002 — `xash3d/engine/edict.h` → Rust (crate `w2_b002`)

## Файлы
- `Cargo.toml` — package `w2_b002`, edition 2021, ноль зависимостей.
- `src/lib.rs` — порт.
- `tests/api.rs` — интеграционные тесты (layout, default, assign/link).
- `SUMMARY.md` — этот файл.

## API

Собственные типы `edict.h` (полное определение, **не** opaque — в этом
заголовке `struct edict_s` раскрыта целиком; `#[repr(C)]`, порядок полей
как в C):

| Rust | C | Поля |
|---|---|---|
| `pub struct edict_s` (9 полей) | `struct edict_s` | `free: qboolean`, `serialnumber: c_int`, `area: link_t`, `headnode: c_int`, `num_leafs: c_int`, `leafnums: [c_short; MAX_ENT_LEAFS]`, `freetime: c_float`, `pvPrivateData: *mut c_void`, `v: entvars_t` |
| `pub type edict_t = edict_s` | `typedef struct edict_s edict_t;` (живёт в `common/const.h`) | alias |
| `pub const MAX_ENT_LEAFS: usize = 48` | `#define MAX_ENT_LEAFS 48` | |

`Default` для `edict_s` — ручной `impl` (derive не покрывает `[c_short; 48]`),
остальные структуры — derive `Default` (нулевая инициализация, как C).

### Dep-типы (локальные, `integrator: dedup`)

| Тип | Источник в C | Почему локально |
|---|---|---|
| `qboolean` (`#[repr(C)]` enum `False=0`/`True=1`, + `FALSE`/`TRUE`, `From<bool>` в обе стороны) | `common/xash3d_types.h`: `enum { false, true }` | поле `free`; 4 байта как в C (в C++-сборке `int`) |
| `byte = u8`, `vec_t = f32` | `common/xash3d_types.h` | поля `controller`/`blending` в `entvars_t` |
| `Vec3` (`#[repr(C)]`, 3×`f32`) + `pub type vec3_t = Vec3` | `typedef vec_t vec3_t[3];` | поля `vec3_t` в `entvars_t` |
| `string_t = c_int` | `common/const.h` | строковые поля `entvars_t` |
| `link_s`/`link_t` (`prev`/`next: *mut link_s`, 2 поля) | `common/const.h` | **по значению** в `edict_s.area` — нужен полный размер |
| `entvars_t` (123 поля, `#[repr(C)]`) | `engine/progdefs.h` (`typedef struct entvars_s`) | **по значению** в `edict_s.v` — opaque невозможен, ломает layout; указатели на `edict_t` — `*mut edict_t` |

## Layout (проверено, не на глаз)

Эталон снят компиляцией C-программы, собранной дословной вырезкой тел
структур из `progdefs.h`/`edict.h` (`sizeof`/`offsetof`, gcc, 64-бит):
`sizeof(entvars_t)=720`, `sizeof(edict_t)=864`, `sizeof(link_t)=16`.
В Rust-тестах `layout_64_matches_c` зашиты те же числа: размеры + смещения
всех 9 полей `edict_t`, 2 полей `link_t` и 52 контрольных полей `entvars_t`
(от `classname=0` до `euser4=712`). Полнота полей проверена скриптом
сравнения C ↔ Rust: `entvars_t` 123 == 123, `edict_s` 9 == 9, порядок совпал.

## Тесты

`cargo test`: **7 passed, 0 failed** (0 unit, 7 интеграционных, 0 doc),
варнингов нет. Покрытие: константы/`qboolean`-конверсии, `Vec3`-alias,
typedef-aliases (`link_t`/`edict_t`), zeroed-`Default`, assign/link
(указатели, `pvPrivateData`, `area.next`), portable-соотношения размеров
и точный 64-битный layout выше.

## NEEDS

- `globalvars_t` из `engine/progdefs.h` **не портирована**: `edict.h`
  подключает заголовок целиком, но ни одно поле `edict_s`/`entvars_t` на
  `globalvars_t` не ссылается. Если progdefs-батч её сделает —
  `entvars_t`/`Vec3`/`qboolean`/`string_t`/`byte`/`link_t` отсюда
  дедуплицировать против неё (все помечены `integrator: dedup`).
- `entvars_t` здесь — полный локальный дубль `progdefs.h` (иначе layout
  `edict_t` неверен); при интеграции заменить общим определением.
- `Vec3`/`vec3_t` — локальный `repr(C)`-эквивалент `float[3]`
  (по образцу W0-B020/W1-B026); при интеграции смапить на skeleton `Vec3`.
- Варианты `qboolean` названы `False`/`True` (C `false`/`true` — ключевые
  слова Rust); константы `FALSE`/`TRUE` сохранены.

## DEDUP wave1F

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`).

- **Заменено (6 типов + 2 константных алиаса)**: `byte`, `vec_t`, `qboolean`, `Vec3`, `vec3_t`, `string_t` — тождественны канону (`byte = u8`, `vec_t = f32`, тот же 4-байтный `#[repr(C)]` enum `qboolean {False=0, True=1}` с `Default=False` и теми же `From<bool>`/`From<qboolean> for bool` у канона, канонический `Vec3{x,y,z: f32}` `#[repr(C)]` с `const fn new`, `vec3_t = Vec3`, `string_t = i32` — локальный был `c_int`, на целевой платформе тождествен `i32`, ширина та же); локальные определения и `From`-impl'ы удалены → single `pub use xtypes::{byte, qboolean, string_t, vec3_t, vec_t, Vec3, QFALSE as FALSE, QTRUE as TRUE};` (`FALSE`/`TRUE` — канонические `QFALSE`/`QTRUE` под исходными именами).
- **Оставлено локально по канону**: ничего (0). (`link_s`/`link_t`, `entvars_t`, `edict_s`/`edict_t`, `MAX_ENT_LEAFS` в `xtypes` отсутствуют — не тронуты.)
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W2-B002 cargo test`): lib 0, интеграционный `tests/api.rs`: `test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`, doc-tests 0 — итого **7 passed, 0 failed**. `target/` и `Cargo.lock` в батче удалены.
