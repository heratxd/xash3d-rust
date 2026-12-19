# W1-B033 — `xash3d/common/wadfile.h` (96 строк)

Порт одного заголовка в standalone-крейт `w1_b033` (edition 2021, zero deps).

## API

Константы (имена как в C):

- `IDWAD3HEADER: u32 = 0x3344_4157` — `(('3'<<24)+('D'<<16)+('A'<<8)+'W')`, LE-магия `"WAD3"`.
- `ATTR_*` (`u32`): `ATTR_NONE=0`, `ATTR_READONLY=1<<0`, `ATTR_COMPRESSED=1<<1`, `ATTR_HIDDEN=1<<2`, `ATTR_SYSTEM=1<<3` (поля `dlumpinfo_t->attribs`).
- `TYP_*` (`i32`): `TYP_ANY=-1`, `TYP_NONE=0`, `TYP_LABEL=1`, `TYP_PALETTE=64`, `TYP_DDSTEX=65`, `TYP_GFXPIC=66`, `TYP_MIPTEX=67`, `TYP_RAWDATA=68`, `TYP_COLORMAP2=69`, `TYP_QFONT=70` (поле `dlumpinfo_t->type`).
- `IMG_*` (`i32`): `IMG_DIFFUSE=0`, `IMG_ALPHAMASK=1`, `IMG_NORMALMAP=2`, `IMG_GLOSSMAP=3`, `IMG_GLOSSPOWER=4`, `IMG_HEIGHTMAP=5`, `IMG_LUMA=6`, `IMG_DECAL_ALPHA=7`, `IMG_DECAL_COLOR=8` (поле `dlumpinfo_t->img_type`).

Структуры (`#[repr(C)]`, алиасы C-имён):

- `Lmp` = `lmp_t` = `lmp_s`: `{ width: u32 @0, height: u32 @4 }` — size 8, align 4 (`.LMP`).
- `Mip` = `mip_t` = `mip_s`: `{ name: [c_char;16] @0, width: u32 @16, height: u32 @20, offsets: [u32;4] @24 }` — size 40, align 4 (`.MIP`).

Enum'ов в исходнике нет — только `#define`-группы, портированы как `pub const`.
Файлов/функций в заголовке нет.

## NEEDS

- `BIT(n)`: макрос вне этого заголовка — `engine/common/common.h:75` / `mainui/Primitive.h:19`, `(1U << (n))`. Здесь локально развёрнут в литералы `1U<<n` в `ATTR_*`; при интеграции заменить на общий dedup-`BIT`.
- `dwadinfo_t` / `dlumpinfo_t`: в `wadfile.h` только упомянуты в комментарии формата (строки 26-32, 38, 45, 57); реальных определений в этом файле нет. Они живут в `engine/common/filesystem.h` (дубли `IDWAD3HEADER`/`TYP_ANY`/`TYP_NONE` там же) — сюда намеренно не тащил, dedup при интеграции общего WAD-модуля.
- Типы констант: `ATTR_*` — `u32` (из-за `1U`), `TYP_*`/`IMG_*` — `i32` (C-литералы `int`, включая `-1`); в `dlumpinfo_t` поля `signed char`, при записи приводить кастом. `IDWAD3HEADER` — `u32`.

## Проверка

`cargo test` зелёный: spot-проверки всех констант, `size_of`/`align_of`/`offset_of` для `lmp_t` (8/4, 0/4) и `mip_t` (40/4, 0/16/20/24).
