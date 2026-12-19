# W3-B040 — img_bmp.c → Rust

Источник: `xash3d/engine/common/imagelib/img_bmp.c` (483 строки, `Image_LoadBMP` + `Image_SaveBMP`).
Крейт: `w3_b040`, edition 2021, 0 зависимостей, `src/lib.rs` — 1345 строк, 12 pub fn, 20 тестов.

## API (done, REAL)

Загрузка — `image_load_bmp(name, buffer, LoadOptions) -> Result<LoadOutcome, BmpError>`
(+ C-алиас `Image_LoadBMP`):

- byte-exact для всех глубин C: **1, 4, 8, 16, 24, 32 bpp**, только `BI_RGB` и `bitmapHeaderSize == 0x28`;
- проверки в порядке C: `reserved0 != 0`, `planes != 1`, магия `BM`, размер заголовка,
  `fileSize != filesize` — только ворнинг (`LoadOutcome::file_size_mismatch`, загрузка продолжается);
- `Image_ValidSize` повторён локально: ширина/высота в (0, 8196];
- палитра для `<= 8` bpp: `colors == 0` → `256` и `(1<<bpp)*4` байт, иначе `colors*4`;
- `overview_loading` + 8 bpp: зелёный (B=0,G=255,R=0) → прозрачный черный + `IMAGE_HAS_ALPHA`, остальным alpha=255;
- `keep_8bit` (`IL_KEEP_8BIT`) + 8 bpp: `PF_INDEXED_32`, индексы в буфере, палитра 1024 байта R,G,B,A, `IMAGE_HAS_COLOR`;
- qfont-хак `#XASH_SYSTEMFONT_001` (префикс 20 байт): `IMAGE_HAS_ALPHA`, в 4 bpp белый RGB и alpha из `palette[idx][2]`;
- паддинги строк и переворот снизу-вверх — по формулам C для каждой глубины (16 bpp — с порядком записи переменных C);
- флаги `IMAGE_HAS_COLOR`/`IMAGE_HAS_ALPHA` (32 bpp при alpha != 255) — как в C;
- `bitmapDataOffset` игнорируется, данные идут сразу за заголовком/палитрой (копирует поведение C).

Сохранение — `save_bmp(name, pix, SaveOptions) -> Result<SaveOutput, BmpError>`
(+ `Image_SaveBMP`, `save_bmp_to_bytes`, `save_bmp_clipboard_bytes`):

- типы `PF_INDEXED_24/32` (1 байт/пиксель), `PF_RGB_24` (3), `PF_RGBA_32` (4), иначе ошибка с именем из `PFDesc`;
- `biTrueWidth = (width + 3) & ~3`, паддинг-пиксели нулевые (`Mem_Alloc` в C зануляет);
- заголовок `bmp_t` (52 байта LE) + палитра RGBQUAD (B,G,R,Reserved; reserved из alpha только для `PF_INDEXED_32`);
- строки снизу-вверх, R/B swap для 24/32 bpp;
- clipboard-ветка: только BITMAPINFOHEADER (40 байт со смещения bmp_t 12) + палитра + биты, без `BM`;
- guard в порядке C: существует файл и нет overwrite и не clipboard → `AlreadyExists`; пустой буфер → `EmptyBuffer`.

## Stub / снаружи (NEEDS при интеграции)

- ФС (`FS_FileExists`/`FS_Open`/`FS_Write`/`FS_Close`) и `Sys_SetClipboardData` крейт не вызывает:
  наличие файла приходит в `SaveOptions.file_exists`, результат — байты (`SaveOutput::File`/`Clipboard`) вызывающему.
- `Image_GetPaletteBMP` (img_utils.c) не портирован: только флаг `LoadOutcome::palette_bmp_installed`.
- `MsgDev` → `BmpError` / `file_size_mismatch`; `host.overview_loading`, `IL_KEEP_8BIT`, `IL_ALLOW_OVERWRITE`,
  `host.write_to_clipboard` → поля опций.
- `Image_ValidSize` повторён локально константами `IMAGE_MAXWIDTH/HEIGHT=8196` (оригинал в img_utils.c).

## NEEDS (dedup)

- `pixformat_t`, `IMAGE_HAS_ALPHA/COLOR`, `IL_KEEP_8BIT/ALLOW_OVERWRITE`, имена `PFDesc` — локальные копии
  из common.h/img_main.c (во многих батчах те же enum) свести в один общий тип.
- `RgbData` — минимальный `rgbdata_t`: нет `depth/encode/numMips/fogParams/size`-семантики движка.
- `bmp_t`/`RgbQuad` — при слиянии imagelib вынести в общие заголовки BMP.
- При подключении img_utils: связать `palette_bmp_installed` с реальным `Image_GetPaletteBMP` и его таблицей.

## Отступления от C (только безопасность, на валидных файлах не видны)

- 1 bpp: C off-by-one (`++column == columns` после записи пикселя, индекс пикселя = column) не повторён — в C он пишет лишний пиксель за строку (на последней строке — за буфер); Rust тормозит на последнем валидном пикселе (`column == columns_i - 1`), тест `load_1bpp_bits` (w=10) зелёный.
- Обрезанный буфер → `BmpError::Truncated/TooSmall` вместо C OOB-чтений.
- Палитра > 256 записей → `InvalidPaletteSize` вместо переполнения стека `palette[256][4]` в C.
- Ширина/высота валидируются по полным значениям до усечения в `u16` (C-квирки `word` при >65535 и `abs(INT_MIN)` не повторены).
- Палитра за пределами прочитанных байт нулевая (в C — неинициализированная).
