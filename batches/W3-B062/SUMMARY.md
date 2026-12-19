# W3-B062 — libmpg/mpeghead.h (63 строки)

Портирован точно: header-only, без структур/таблиц. Макросы `HDR_*_VAL(h)` —
как `const fn hdr_*_val(h: u32) -> u32` с формулой `(h & MASK) >> SHIFT`.
Битфилдов нет (в оригинале их тоже нет — только маски/сдвиги).

## API (src/lib.rs, 13 масок + 13 val-функций + 3 составные маски + 1 предикат)

Константы масок (`u32`): `HDR_SYNC` 0xffe00000, `HDR_VERSION` 0x00180000,
`HDR_LAYER` 0x00060000, `HDR_CRC` 0x00010000, `HDR_BITRATE` 0x0000f000,
`HDR_SAMPLERATE` 0x00000c00, `HDR_PADDING` 0x00000200, `HDR_PRIVATE` 0x00000100,
`HDR_CHANNEL` 0x000000c0, `HDR_CHANEX` 0x00000030, `HDR_COPYRIGHT` 0x00000008,
`HDR_ORIGINAL` 0x00000004, `HDR_EMPHASIS` 0x00000003.

Функции извлечения (сдвиг): `hdr_sync_val` (21), `hdr_version_val` (19),
`hdr_layer_val` (17), `hdr_crc_val` (16), `hdr_bitrate_val` (12),
`hdr_samplerate_val` (10), `hdr_padding_val` (9), `hdr_private_val` (8),
`hdr_channel_val` (6), `hdr_chanex_val` (4), `hdr_copyright_val` (3),
`hdr_original_val` (2), `hdr_emphasis_val` (0) — все `const fn(u32) -> u32`.

Составные маски: `HDR_CMPMASK` = SYNC|VERSION|LAYER|SAMPLERATE;
`HDR_SAMEMASK` = SYNC|VERSION|LAYER|BITRATE|SAMPLERATE|CHANNEL|CHANEX;
`HDR_SAMPMASK` = VERSION|SAMPLERATE.

Предикат: `hdr_free_format(head: u32) -> bool` = `head & HDR_BITRATE == 0`
(в C: `!(head & HDR_BITRATE)`, free-format = нулевой битрейт).

## NEEDS

- Нет: зависимостей нет (ZERO deps), внешних типов нет, dedup не нужен.
- Потребителям (layer3/layer12 и т.п.) понадобятся эти константы/функции как есть.
