# W3-B041 — img_dds.c

Порт `xash3d/engine/common/imagelib/img_dds.c` (324 строки) в standalone-крейт
`w3_b041` (edition 2021, zero deps): `src/lib.rs` + inline-тесты.

## Что сделано (реальная логика, byte-exact с C)

- Заголовок: `DdsHeader`/`DdsPixf`/`DdsCaps` (128 байт, LE, все смещения полей
  `dds_t`/`dds_pixf_t`/`dds_caps_t` из imagelib.h), `DdsHeader::parse`;
  проверки `dwIdent == 'DDS '`, `dwSize == 124`, `dsPixelFormat.dwSize == 32`,
  `filesize >= 128`.
- `image_check_dxt3_alpha` / `image_check_dxt5_alpha` — побайтно повторяют
  циклы C, включая quirks:
  - DXT3: сравнивается ЦЕЛОЕ `sAlpha == 0` до сдвига `>>= 4` (нулевой младший
    ниббл при ненулевых старших не детектится; клиппинг по краям сохранён);
    неиспользуемый `bitmask` из C опущен (на результат не влиял).
  - DXT5: `bits` берётся из байт 5..8 блока, проверяются только `j=2,3`
    (ряды 0,1 игнорируются), условие `bits & 7 != 0`, сдвиг `>>= 3`.
  - OOB-указателей в C нет: обрезанный блок → `false` (документированное
    отклонение от UB).
- `image_dxt_get_pixel_format` — REAL: FourCC DXT1..DXT5 (DXT2→DXT3 и
  DXT4→DXT5 с fallthrough-сбросом `IMAGE_HAS_ALPHA`), некомпресс 32→BGRA_32 /
  24→BGR_24, DUDV/LUMINANCE/прочее→UNKNOWN; мутации: `dwDepth=1` без
  `DDS_VOLUME`, `IMAGE_CUBEMAP` при `COMPLEX|CUBEMAP`, `num_mips` только при
  `DDS_MIPMAPCOUNT` (усечение uint→byte как в C).
- `image_dxt_get_linear_size` — REAL: DXT1=`ceil/4` блоки ×8, DXT3/5 ×16,
  24бит ×3, 32бит ×4, иначе 0 (wrapping `i32`-арифметика C).
- `image_dxt_calc_mipmap_size` — REAL: сумма по мипам, `max(1, dim>>i)`,
  сдвиг `wrapping_shr` (x86-маска при i≥32 вместо UB).
- `image_dxt_calc_size` — REAL: приоритет веток C (CUBEMAP ×6 →
  MIPMAPCOUNT → LINEARSIZE|PITCH=`dwLinearSize` → else мипы); несовпадение
  с размером файла → 0. Возврат `usize` (в C усечение до `uint`; на реальных
  размерах разницы нет).
- `image_dxt_adjust_volume` — REAL: при `dwDepth>1` пересчёт `dwLinearSize`
  и установка `DDS_LINEARSIZE`.
- `image_load_dds(name, buffer, il_flags) -> Option<LoadedDds>` — REAL:
  усечение `width/height/depth` в `u16` как присваивание в `word`,
  `Image_ValidSize` (0 или >8196 → отказ), DXT без `IL_DDS_HARDWARE` →
  молчаливый отказ, UNKNOWN → отказ, `encode = dwReserved1[0] as u16`,
  ветки YCoCg / NORMAL_AG_* → только `HAS_COLOR` (альфа не проверяется),
  default-ветка → проверка альфы только для своей BC-семьи (else-if как в C),
  payload копируется в `data`, ставится `IMAGE_DDS_FORMAT`.
  Несохраняемое состояние: в C `Image_LoadDDS` не сбрасывает глобальную
  `image` (это делает вызывающий); здесь каждый вызов стартует с
  `ImageState::default()`.
- Константы: все `DDS_*` флаги (dwFlags1/2, caps1/2), `TYPE_DXT1..5`
  (включая ATI1/2 — в файле НЕ поддержан → UNKNOWN), `PF_*` (0..10),
  `IL_DDS_HARDWARE=BIT(4)`, `DXT_ENCODE_*` (0x1A01..0x1A09),
  `IMAGE_CUBEMAP/HAS_ALPHA/HAS_COLOR/DDS_FORMAT`, `DDSHEADER`.

## Заглушки / нет в C

- BC-распаковки в RGBA в C НЕТ: payload копируется как есть, дальше с ним
  работает GL-загрузчик по `IMAGE_DDS_FORMAT`. Это не заглушка, а семантика
  оригинала — некомпресс-путь тоже отдаёт сырые BGR/BGRA байты.
- Логи `MsgDev` не выводятся (**dedup**) — только `Option`/коды возврата.
- `image_check_flag(flags, bit)` — объединённые `cmd|force` флагов (в C две
  маски глобальной `image`; вызывающий передаёт сумму).

## NEEDS

- **dedup**: типы `DdsHeader/DdsPixf/DdsCaps`, `PF_*`, `IMAGE_*`, `IL_*`,
  `DXT_ENCODE_*` и `ImageState` заменить общими imagelib-типами крейта при
  интеграции (здесь локальные копии из `imagelib.h`/`common.h`).
- **dedup**: хук логгера для `MsgDev(D_WARN/D_ERROR)` из `Image_LoadDDS` и
  `Image_DXTCalcSize` (тексты сообщений есть в комментах C; возвраты
  сохранены).
- Интегратору: передавать `IL_DDS_HARDWARE` в `il_flags` на платформах с
  HW-DXT (sdl/android в C ставят сами), иначе DXT1/3/5 будет отклоняться —
  как в оригинале.

## Тесты

17 inline-тестов: парсинг/смещения, все форматы `GetLinearSize`, FourCC
(DXT1/2/3/4/5/unknown), некомпресс 32/24/16/DUDV/LUMINANCE, VOLUME/
CUBEMAP/MIPMAPCOUNT-мутации, цепочка мипов, все 4 ветки `CalcSize`,
`AdjustVolume`, quirks альфа-проверок (DXT3 нулевой младший ниббл не ловится,
DXT5 ряды 0-1 игнорируются, клиппинг), отказы заголовков/размеров/форматов/
без HW-флага, кубемапа/объём в `load`, encode-ветки альфы, бит-в-бит константы.
