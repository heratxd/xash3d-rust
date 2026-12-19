# W3-B057 — `soundlib/libmpg/getbits.h` → Rust

Порт файла `xash3d/engine/common/soundlib/libmpg/getbits.h` (76 строк) в
`batches/W3-B057/` (пакет `w3_b057`, edition 2021, ноль зависимостей,
`src/lib.rs`, `#![forbid(unsafe_code)]`, `unsafe` нет). Реально
перенесены все макросы и единственная функция, с исходным порядком
операций, усечениями и продвижением указателя.

## API

Типы (dedup-to-skeleton, см. NEEDS):

- `GetbitsFrame<'a>` — локальный stand-in bitstream-полей
  `mpg123_handle_t` (`bitindex`, `wordpointer`, `ultmp`, `uctmp` из
  `mpg123.h`). Сырой `wordpointer` заменён парой «полный буфер
  `buffer: &mut [u8]` + `wordpointer_offset: isize`», чтобы `backbits`
  мог откатываться назад, как C-указатель. Поля публичные, как в C.
- `Byte`/`byte = u8`, `Ulong`/`ulong = core::ffi::c_ulong`,
  `Uint`/`uint = core::ffi::c_uint`, `Long`/`long = core::ffi::c_long`
  — ширина следует за C `unsigned char/long/int/long` платформы
  (Linux LP64: 8/64/32/64 бит).
- `BITSHIFT: u32` = `(sizeof::<Ulong>() - 1) * 8` — 56 на LP64,
  24 на ILP32 (как C-макрос).

Конструкторы/доступ к указателю:

- `GetbitsFrame::new(buffer)`, `::with_position(buffer, offset, bitindex)`
- `wordpointer_index()`, `set_wordpointer_index(isize)` — аналог вычитания/
  присваивания указателя (`parse.c`: `wordpointer = bsbuf + k`, `= bsbuf`)
- `wordpointer() -> &[u8]`, `wordpointer_mut() -> &mut [u8]` — остаток от
  текущего указателя; записи вида `fr->wordpointer[0] = ..` делаются через
  `wordpointer_mut()[i]`

Операции (метод на `GetbitsFrame` + свободная функция с C-именем):

- `backbits(fr, nob)` / `fr.backbits(nob)` — `bitindex -= nob;
  wordpointer += bitindex >> 3` (арифметический сдвиг, при отрицательном
  `bitindex` указатель идёт назад); `bitindex &= 0x7`
- `getbitoffset(fr)` / `fr.getbitoffset() -> i32` — `(-bitindex) & 0x7`
- `getbyte(fr)` / `fr.getbyte() -> u8` — `*wordpointer++`
- `skipbits(fr, nob) -> Ulong` / `fr.skipbits(nob)` — 3 байта, сдвиг на
  `bitindex`, маска `0xffffff`, сдвиг на `24 - nob`, результат в `ultmp`
  (возвращается, как макрос-выражение в C)
- `getbits_fast(fr, nob) -> Ulong` / `fr.getbits_fast(nob)` — первый байт
  обрезан к `byte` после сдвига, второй подмешан `>> 8`, затем
  `<< nob >> 8`; результат в `ultmp`
- `get1bit(fr) -> u8` / `fr.get1bit()` — `uctmp = (byte)(*wordpointer <<
  bitindex)`, возврат `uctmp >> 7` (0/1; в C результат `int`)
- `getbits(fr, number_of_bits) -> Uint` / `fr.getbits(nob)` — локальный
  `rval` (не `ultmp`), 3 байта lookahead, маска `0xffffff`, сдвиг на
  `24 - nob`, продвижение как у `skipbits`
- `refresh_mask(fr, mask: &mut Ulong, num: &mut i32, part2remain: &mut i32)`
  / `fr.refresh_mask(...)` — C `REFRESH_MASK`: пока `num < BITSHIFT`,
  `mask |= (ulong)getbyte(fr) << (BITSHIFT - num)`, `num += 8`,
  `part2remain -= 8` (безусловно; может уйти в минус — как в C)
- `refresh_mask_long(fr, mask: &mut Long, ...)` — тот же `REFRESH_MASK`
  для `layer3.c`-типа `long mask` (битовый образ сохраняется через `as`)

Тесты: `tests/port.rs` — ручные трассировки (12+8 бит, 24 бита, `nob=0`,
`getbits_fast` 4/8 бит и усечение `(byte)(0xFF<<7)`, последовательность
`get1bit`, `skipbits` 8/0, `backbits` через границу байта в минус,
`getbyte`, `REFRESH_MASK` до `BITSHIFT` и no-op, `refresh_mask_long`
в отрицательный `mask`, запись через `wordpointer_mut`, panic на
недостатке lookahead у `getbits`).

## NEEDS

- **Dedup → скелет:** `GetbitsFrame` — локальный stand-in полей
  `mpg123_handle_t { int bitindex; byte *wordpointer; ulong ultmp;
  byte uctmp; }` плюс алиасы `Byte/Ulong/Uint/Long`. При интеграции
  заменить на поле скелетного хэндла: тогда свободные функции с
  C-именами (`getbits`, `getbits_fast`, `skipbits`, `get1bit`,
  `getbyte`, `backbits`, `getbitoffset`, `refresh_mask[_long]`) ложатся
  на хэндл без изменений логики, а `wordpointer/isize`-offset —
  на указатель/`bsbuf`-индекс скелета.
- **Локали вызывающего остаются у вызывающего:** `REFRESH_MASK` в C —
  макрос над локалями `layer3.c` (`int num`, `long mask`,
  `int part2remain`), поэтому в порту это явные `&mut`-параметры
  `refresh_mask`/`refresh_mask_long`, а не поля фрейма.
- **Пре-кондишны (в C — UB при нарушении):** `bitindex` вне макросов
  в `0..=7`; `nob`/`number_of_bits` в `0..=24` у `getbits`/`skipbits`
  (у `getbits_fast` вызывающие ≤ 8); откат `backbits` не выходит за
  начало буфера (`parse.c` для этого копирует backstep в начало
  буфера перед установкой указателя).
- **Lookahead/padding буфера:** `getbits`/`skipbits` читают 3 байта от
  `wordpointer`, `getbits_fast` — 2, `get1bit`/`getbyte` — 1, а
  `REFRESH_MASK` берёт байты безусловно, не проверяя `part2remain`
  (может читать байты padding'а за полезными битами). Гарантирующий
  код (размер `bsbuf`, zero-padding после кадра) остаётся на вызывающей
  стороне, как в C. В Rust чтение за концом — panic среза вместо
  C-чтения мусора/падения.
- **Вне валидных диапазонов:** сдвиги сделаны `wrapping_shl/shr`
  (маска сдвига по ширине слова); в C сдвиг ≥ ширины или на
  отрицательное число — UB, поэтому «совпадения с C» тут быть не
  может по определению. Для валидных диапазонов результат идентичен C,
  включая усечения к `byte` и маску `0xffffff`.
