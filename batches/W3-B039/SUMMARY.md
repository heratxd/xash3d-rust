# W3-B039 — порт `xash3d/engine/common/imagelib/imagelib.h` (328 строк)

Standalone-крейт `w3_b039`, edition 2021, ноль зависимостей, только `src/lib.rs`.
PASS 1: написаны файлы; локально `cargo test` зелёный (4 unit-теста), центральный
прогон — за оркестратором.

## API counts

| Что | Кол-во | Детали |
|---|---|---|
| Собственные struct-типы (typedef) | 8 | `loadpixformat_t` (`loadformat_s`), `savepixformat_t` (`saveformat_s`), `imglib_t` (`imglib_s`), `bmp_t` (анонимная в C, тега нет), `tga_t` (`tga_s`), `dds_pixf_t` (`dds_pf_s`), `dds_caps_t` (`dds_caps_s`), `dds_t` (`dds_s`). Все `#[repr(C)]`, поля 1-в-1, исходные имена (поле `type` → `r#type`). |
| Собственные enum-типы | 2 (11 вариантов) | `side_hint_t`: 8 (`CB_HINT_NO=0` … `CB_FACECOUNT=7`); `image_hint_t`: 3 (`IL_HINT_NO=0`, `IL_HINT_Q1`, `IL_HINT_HL`). |
| `#define`-константы (`uint`) | 47 | `DDSHEADER` + 15 four-cc (`TYPE_DXT1..5`, `TYPE_ATI1/2`, `TYPE_RXGB`, `TYPE_DOLLAR` (=C `TYPE_$`), `TYPE_o/p/q/r/s/t`) + 27 DDS-флагов (dwFlags1: 8, dwFlags2: 7, dwCaps1: 3, dwCaps2: 9) + 4 лимита (`IMAGE_MAXWIDTH/HEIGHT=8196`, `LUMP_MAXWIDTH/HEIGHT=1024`, тип `c_int`). |
| Константы анонимных enum | 9 | `LUMP_*` (5: `LUMP_NORMAL=0` … `LUMP_EXTENDED=4`), `PAL_*` (4: `PAL_INVALID=-1`, `PAL_CUSTOM=0`, `PAL_QUAKE1`, `PAL_HALFLIFE`). Тип в C анонимный — портированы константами `c_int`, без нового типа. |
| Глобальные переменные | 1 | `pub static mut image: imglib_t` (C: `extern imglib_t image;`) с zero-init инициализатором. |
| Функции (только объявления в заголовке) | 38, все `todo!()` | Основной блок `Image_*` (19: `Image_RoundDimensions` … `Image_GetPaletteHL`), загрузчики форматов (9: `Image_LoadMIP/MDL/SPR/TGA/BMP/FNT/DDS/LMP/PAL`), сохранение (2: `Image_SaveTGA/BMP`), `Image_Quantize` (1), утилиты (7: `Image_Reset`, `ImagePack`, `Image_Copy`, `Image_CopyParms`, `Image_ValidSize`, `Image_LumpValidSize`, `Image_CheckFlag`). Имена — как в C; параметры — как есть (префикс `_`), указатели сырые, `const char*` → `*const c_char`, `size_t` → `usize`, `qboolean` — локальный enum ниже. |
| Dep-типы (локальные, `integrator: dedup`) | 6 имён | `byte=u8`, `word=u16`, `uint=c_uint`, `rgba_t=[byte;4]` (`xash3d_types.h`/`const.h`), `qboolean` — `#[repr(C)]`-enum 4 байта + `FALSE`/`TRUE` + `From<bool>` в обе стороны, `rgbdata_t` — полная структура из `common.h:637-650` (`rgbdata_s`, 56 Б). |
| Function-pointer поля | 2 | `loadpixformat_t.loadfunc`, `savepixformat_t.savefunc` → `Option<unsafe extern "C" fn(...)>` (размер указателя, `None` вместо NULL). |

Размеры/оффсеты закреплены unit-тестами: `dds_t`=128 Б (`dsPixelFormat`@76, `dsCaps`@108),
`bmp_t`=52 Б, `tga_t`=18 Б, `loadpixformat_t`=32 Б, `savepixformat_t`=24 Б,
`imglib_t`=136 Б (`rgba`@56, `cubemap`@80, `palette`@104, `fogParams`@112, `tempbuffer`@120),
`rgbdata_t`=56 Б (`palette`@24, `buffer`@32, `size`@48).

## Не портировано

- Закомментированные в C массивы `skyorder_q2`/`skyorder_ms` (imagelib.h:21-22) — в C это
  комментарии, не портировались.
- Закомментированное поле `bmp_t.id` (`//char id[2];`) — не вводилось.
- `rgbaimage_t`: в заголовке отсутствует (и в кодбейзе не встречается) — не вводился;
  ближайший аналог — dep-тип `rgbdata_t`.

## NEEDS (интегратору)

- **dedup dep-типов**: `byte`/`word`/`uint`/`qboolean`/`rgba_t`/`rgbdata_t` помечены
  `integrator: dedup`. Особенно `qboolean`: здесь `#[repr(C)]`-enum 4 байта (как в C),
  а не `bool`-алиас (1 байт) главного крейта — для layout/обмена с C нужен единый выбор;
  приоритет здесь — точные размеры оригинала.
- **Тела 38 функций** — `todo!()`-стабы: реальная реализация в `imglib.c`/`img_*.c`
  (загрузка форматов, ресемпл, палитры, квантизация) — отдельная задача; сигнатуры
  и порядок следуют заголовку точно.
- **`image` (глобальный `imglib_t`)**: дан как `static mut` с нулевым init; при слиянии
  с главным крейтом один экземпляр должен остаться единственным (C — `extern`).
- **Владение указателями**: `imglib_t.rgba/cubemap/palette/tempbuffer/d_currentpal` и
  `rgbdata_t.palette/buffer` — голые nullable-указатели; кто аллоцирует/освобождает
  (`Image_Copy`, `Image_FreeImage`, zone-аллокатор движка) — на стороне реализующих
  функций/вызывающего кода, как в C.
- **`loadformats`/`saveformats`** в `imglib_t` — указатели на таблицы форматов
  (`loadpixformat_t`/`savepixformat_t`); сами таблицы в заголовке не определены
  (живут в .c), здесь только типы дескрипторов.
- **`TYPE_DOLLAR`**: C-имя `TYPE_$` недопустимо как Rust-идентификатор — переименовано
  в `TYPE_DOLLAR`, значение то же (`'$'`).

## REALIZATION PASS (W3-B039)

`todo!()`: **38 тел → 0** (40 grep-хитов до было: 38 тел + 2 упоминания в комментариях).
Тесты: **4 → 13 passed / 0 failed** (`CARGO_TARGET_DIR=/tmp/opencode/real-w3b039 cargo test`, GREEN);
повторная независимая проверка continuation-прохода: `CARGO_TARGET_DIR=/tmp/opencode/real-w3b039b cargo test` — GREEN, 13 passed / 0 failed, `todo!()` в `src/*.rs` = 0.
API/типы/исходные 4 теста сохранены; реализация — `include!` на корне крейта:
`src/core_impl.rs`, `src/quant_impl.rs`, `src/loaders_impl.rs` (типы в `src/lib.rs` без изменений layout).

Архитектура: byte-buffer/state-варианты (`*_state(&mut imglib_t, name, &[u8])`, `*_bytes`) —
основная логика; C-обёртки с исходными сигнатурами работают через глобал `image`
под `IMAGE_LOCK`. Кодеки форматов — за трейтами `ByteImageCodec`/`ByteImageSaver`
(+ статические экземпляры `TGA_CODEC`/`BMP_CODEC`/`DDS_CODEC`/`MIP_CODEC`/...,
`TGA_SAVER`/`BMP_SAVER`): dispatch `Image_Load`/`Image_Save` ходит только через трейты,
интегратор может подменить реализации на sibling-крейты (B040/B041/B044 и т.д.)
без изменения тел dispatch — в этом кройте трейты реализованы портами ниже, не заглушками.
Zone-аллокатор движка заменён `mem_alloc/mem_free/alloc_from_slice/mem_realloc`
(заголовок 16 Б с размером; освобождаемые указатели должны происходить из этого аллокатора).

Disposition по каждой из 38 функций:

| Функции | Источник тел в C | Реализация |
|---|---|---|
| `Image_Reset`, `ImagePack` | img_main.c:98-167 | порт 1-в-1 (`image_reset_state`/`image_pack_state`) |
| `Image_Load` | в imagelib.h объявлена; тело — `FS_LoadImage` img_main.c:222-366 | byte-ветка (`load_internal`): Reset → выбор по расширению/anyformat по таблице `load_game`, hint на формат, первый успешный кодек → `ImagePack`; FS-поиск по диску и cubemap-стороны с диска не портированы (нет FS в byte-окружении) |
| `Image_Save` | объявлена; тело — `FS_SaveImage` img_main.c:375-457 | порт: ext-диispatch через `ByteImageSaver`, cubemap/skybox-стороны суффиксами `skybox_qv1`/`cubemap_v2`, запись `std::fs::write`, сброс `force_flags` (+ pub `FS_SaveImage` с bool-результатом) |
| `Image_FreeImage` | объявлена; тело — `FS_FreeImage` img_main.c:466-475 | free buffer/palette/struct (аллокатор с заголовком) |
| `Image_RoundDimensions`, `Image_ValidSize`, `Image_LumpValidSize`, `Image_CheckFlag` | img_utils.c:210-271 | порт; `NearestPOW` из mathlib.c, `gl_round_down` — `pub static mut gl_round_down: c_int = 0` |
| `Image_PaletteHueReplace` | img_utils.c:448-520 | порт float-логики на срез (`palette_hue_replace_bytes`); C-обёртка считает палитру 768 Б |
| `Image_Copy8bitRGBA`, `Image_AddIndexedImageToPack` | img_utils.c:543-620,1248-1270 | порт на срезы (`copy_8bit_rgba_bytes`, `add_indexed_bytes`); `Host_IsDedicated` = false |
| `Image_ConvertPalTo24bit`, `Image_CopyPalette32bit`, `Image_GetPaletteLMP/BMP/Q1/HL`, `Image_ComparePalette` | img_utils.c:278-446 | порт; палитра Q1 — точные 768 Б из C, HL выведена (отличие только entry 244) |
| `Image_ResampleInternal` | img_utils.c:1030-1069 | nolerp — дословно (fracstep>>1), lerp — двухстадийный эквивалент C (горизонт. строки с усечением в byte, затем вертикаль); same-size/unsupported → входной указатель + `done=false` |
| `Image_FlipInternal` | img_utils.c:1133-1198 | порт индексной арифметики (`flip_bytes`), свап dims при ROT_90 |
| `Image_Copy`, `Image_CopyParms` | img_utils.c:195-203,522-534 | порт (CopyParms: Reset + поля, palette-указатель шарится как в C) |
| `Image_LoadTGA`, `Image_SaveTGA` | img_tga.c:23-312 | полный порт: типы 1/2/3/9/10/11, RLE, colormap 24/32, flip по атрибуту 0x20 (`IL_DONTFLIP_TGA`), `_luma`-хак; save — encode + `std::fs` с проверкой overwrite (`IL_ALLOW_OVERWRITE`) |
| `Image_LoadBMP`, `Image_SaveBMP` | img_bmp.c:35-483 | полный порт: 1/4/8/16/24/32bpp, pad, keep-8bit ветка, qfont-хак, `biTrueWidth=(w+3)&~3`; без clipboard-ветки и `host.overview_loading` (хост-флагов нет, трактуются как false) |
| `Image_LoadDDS` | img_dds.c:241-324 | порт: проверки заголовка, `Image_DXTGetPixelFormat`/`CalcSize`/`AdjustVolume`, гейт `IL_DDS_HARDWARE` для DXT, `Image_CheckDXT3Alpha`/`CheckDXT5Alpha` (включая j=2..4 в DXT5), encode из `dwReserved1[0]` |
| `Image_LoadMIP/MDL/SPR/LMP/FNT/PAL` | img_wad.c:28-498 | порт: HL/Q1-ветки MIP (luma/sky/fogParams, decal-ветка пропущена: `host.decal_loading`=false), SPR по hint, LMP (`palette.lmp`/`conchars`-хаки), FNT (qfont 1044 Б, `QCHAR_WIDTH=16`), PAL (rendermode из `#`-имени), MDL через `g_mdltexdata` (+ pub `Image_SetMDLPointer`) |
| `Image_Quantize` | img_quant.c:436-478 | полный порт нейросети Деккера (`quantize_bytes`): initnet/learn/contest/alter* /unbiasnet/inxbuild/inxsearch константы 1-в-1 |
| `Image_AddRGBAImageToPack` | **тела в C нет** (только объявление imagelib.h:280) | inferred-аналогично AddIndexed: size/alloc/memcpy в `image.rgba`, `type=PF_RGBA_32` если не задан |
| `Image_SetPixelFormat` | **тела в C нет** | `image.bpp = PF_DESC[image.type].bpp` (по комментарию поля bpp в imagelib.h:76) |
| `Image_CopyPalette24bit` | **тела в C нет** | inferred-аналогично 32bit: 768 Б RGB из `d_currentpal` |

Добавлено сверх заголовка (для тел и интегратора): константы `PF_*`, `IL_*`, `IMAGE_*`,
`DXT_ENCODE_*`, `QCHAR_WIDTH`, `STUDIO_NF_TRANSPARENT`; `bpc_desc_t` + `PF_DESC[10]`;
таблицы `LOAD_FORMATS_GAME/NULL`, `SAVE_FORMATS_GAME/NULL` и `Image_Init` (img_utils.c:166-187,
HOST_NORMAL-ветка), `Image_SetForceFlags`/`Image_AddCmdFlags`, `Image_SetMDLPointer`, `FS_SaveImage`.

Защитные отступления от C-UB (задокументированы в коде): обрезанные буферы → `false` вместо
чтения за границей; неизвестный тип TGA → `false`; wrap в quantize-`learn` при `step > len`
(C вычитает один раз и читает за границей на крошечных картинках); save-TGA с alpha-флагом
и RGB24-источником → `None/false` (в C — OOB-чтение); null-указатели → `false`/no-op.
