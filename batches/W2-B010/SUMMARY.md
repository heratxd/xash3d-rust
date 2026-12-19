# W2-B010 — порт `xash3d/engine/sprite.h`

Источник: `sprite.h` (102 строки; `.spr` — Half-Life спрайты с Xash3D-расширениями).
Трогали только `batches/W2-B010/`. Крейт: пакет `w2_b010`, edition 2021,
zero deps, без `unsafe`. Все типы — `#[repr(C)]`, порядок полей и
дискриминанты 1-в-1 как в C (`int` -> `i32`, `float` -> `f32`).
Внешних dep-типов нет (файл использует только `int`/`float` и собственные
типы) — dedup не требуется.

## API (Rust, `src/lib.rs`)

| C | Rust |
|---|---|
| `IDSPRITEHEADER` | `pub const IDSPRITEHEADER: i32` = `'P'<<24 \| 'S'<<16 \| 'D'<<8 \| 'I'` (`0x5053_4449`, LE-байты `"IDSP"`) |
| `SPRITE_VERSION` | `pub const SPRITE_VERSION: i32 = 2` |
| `synctype_t` (2) | `enum synctype_t`: `ST_SYNC=0`, `ST_RAND=1` |
| `frametype_t` (3) | `enum frametype_t`: `FRAME_SINGLE=0`, `FRAME_GROUP`, `FRAME_ANGLED` (Xash3D ext) |
| `drawtype_t` (4) | `enum drawtype_t`: `SPR_NORMAL=0`, `SPR_ADDITIVE`, `SPR_INDEXALPHA`, `SPR_ALPHTEST` |
| `angletype_t` (5) | `enum angletype_t`: `SPR_FWD_PARALLEL_UPRIGHT=0`, `SPR_FACING_UPRIGHT`, `SPR_FWD_PARALLEL`, `SPR_ORIENTED`, `SPR_FWD_PARALLEL_ORIENTED` |
| `facetype_t` (2) | `enum facetype_t`: `SPR_CULL_FRONT=0`, `SPR_CULL_NONE` |
| варианты enum (C: глобальные константы) | плоские `pub const` с теми же именами (`ST_SYNC` … `SPR_CULL_NONE`, 16 шт.) + у каждого enum `ALL`, `as_c_int()`, `from_c_int()` (`None` вне диапазона) |
| `dsprite_t` | `struct dsprite_t` (40 байт): `ident, version, type_, texFormat, boundingradius, bounds[2], numframes, facetype, synctype` |
| `dspriteframe_t` | `struct dspriteframe_t` (16 байт): `origin[2], width, height` |
| `dspritegroup_t` | `struct dspritegroup_t` (4 байта): `numframes` |
| `dspriteinterval_t` | `struct dspriteinterval_t` (4 байта): `interval: f32` |
| `dframetype_t` | `struct dframetype_t` (4 байта): `type_: frametype_t` |

## Семантика / отклонения

- Имена типов, полей и вариантов — как в C; C-поле `type` (ключевое слово
  Rust) переименовано в `type_` в `dsprite_t` и `dframetype_t` (ABI не меняется).
- `Default` у структур = нули, у enum = первый вариант (`0`), как C zero-init
  (`drawtype_t`/`facetype_t`/… без `Eq` только у `dspriteinterval_t` из-за `f32`).
- Include guard не портирован. Комментарий C у `ident` (`LittleLong 'ISPR'`)
  сохранён как есть, хотя `IDSPRITEHEADER` в LE — `"IDSP"`.
- Размеры/оффсеты (allow-pass, все `align=4`): enum'ы по 4 байта;
  `dsprite_t` 40 (оффсеты полей 0,4,…,36 без паддинга), `dspriteframe_t` 16,
  остальные структуры по 4 — проверено `size_of`/`offset_of` тестами.

## Тесты (8, все зелёные: 6 unit в `src/lib.rs` + 2 интеграционных в `tests/api.rs`)

Значения `IDSPRITEHEADER` (hex, формула, LE-байты `"IDSP"`) и `SPRITE_VERSION=2`;
дискриминанты всех 16 вариантов и roundtrip `from_c_int`/`as_c_int`, отказ
вне диапазона; плоские константы = варианты; `size_of`/`align_of` всех
типов; `offset_of` всех полей `dsprite_t`/`dspriteframe_t` и одиночных полей;
`Default`-нули; внешний smoke сборки заголовка `.spr` и записей кадра/группы/интервала.

## NEEDS

Нет. Файл самодостаточен: внешних типов нет, dep-типов для dedup нет.
Загрузчик/парсер `.spr` (чтение с диска, `LittleLong` и т.д.) живёт в других
файлах и в этот батч не входит — потребитель читает/пишет эти структуры напрямую.
