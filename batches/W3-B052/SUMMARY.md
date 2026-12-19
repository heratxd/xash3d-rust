# W3-B052 — libmpg/dct36.c → Rust

Источник: `xash3d/engine/common/soundlib/libmpg/dct36.c` (321 строка).
Пакет: `w3_b052`, edition 2021, zero deps, только `src/lib.rs`.

## Сделано (REAL, не stub)

- `dct36(inbuf, o1, o2, wintab, tsbuf)` — IMDCT длинных блоков, построчно
  по C: две in-place кумулятивные суммы в `inbuf`, чётная часть (9-point
  IDCT на `COS6_2/COS6_1/cos9`, уточнение на `cos18`), нечётная часть
  (`tfcos36[17-k]`), финальный `MACRO(v)`, v=0..8 — запись в `o2` и
  накопление в `tsbuf` со страйдом `SBLIMIT`.
- `dct12(inp, rawout1, rawout2, wi, ts)` — IMDCT коротких блоков: три
  прохода с оффсетами 0/+1/+2 (C `in++`), `DCT12_PART1`/`DCT12_PART2`
  перенесены дословно (порядок присваиваний сохранён), store vs `+=`
  по блокам как в C, включая обнуление `out2[12..17]` в третьем блоке.
- Арифметика — чистый `f32` в том же порядке, что C (`REAL_MUL(x,y)=(x)*(y)`
  в этом билде, без FMA-слияния): `a*b+c` не превращается в `mul_add`.
- Константы/таблицы (точные f32-литералы, см. DEDUP ниже):
  `SBLIMIT=32`, `SSLIMIT=18`, `COS6_1`, `COS6_2`, `COS9[3]`, `COS18[3]`,
  `TFCOS12[3]`, `TFCOS36[9]`.
- Удобные обёртки `dct36_array` / `dct12_array` на массивах фиксированного
  размера поверх слайс-API.
- Тесты: таблицы, dct36 zero→zero, dct36 impulse (finite/nonzero/мутация
  inbuf), dct12 zero→zero, dct12 impulse (finite/nonzero).

## DEDUP (помечено в коде)

Таблицы `COS6_1/COS6_2/cos9/cos18/tfcos12/tfcos36` в `dct36.c` не определены:
их считает `init_layer3()` в `layer3.c` как `(float)(double …)`. Здесь они
приведены локальными копиями с пометкой `DEDUP`. При сведении с batch'ем
Layer III таблицами должен владеть один владелец (`init_layer3` /
`DctTables`), отсюда — эти const'ы.

## Stub

Нет. Обе C-функции портированы полностью.

## NEEDS

- Оркестратору: дедуп таблиц с Layer III (см. выше); `init_layer3` сам
  здесь не портирован (только его константы, нужные `dct36.c`).
- Ограничение Rust-API: слайсы не должны алиаситься (в C указатели могли);
  `tsbuf`/`ts` — страйд `SBLIMIT`, обычно выделяется как `[SBLIMIT*SSLIMIT]`.
- Центральный `cargo test` — за оркестратором (PASS 1: только файлы).
