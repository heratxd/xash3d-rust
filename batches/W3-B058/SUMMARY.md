# W3-B058 — `soundlib/libmpg/huffman.h` → Rust (FIX/CONFIRM)

Порт `xash3d/engine/common/soundlib/libmpg/huffman.h` (336 строк) +
decode-хелперы из `layer3.c`/`getbits.h` в `batches/W3-B058/`
(пакет `w3_b058`, edition 2021, ZERO deps, `src/lib.rs` — 713 строк).

> **Расхождение метки:** в постановке батч помечен как
> `engine/common/sys_con.c`, но фактически на диске лежит порт
> `huffman.h` (заголовок `src/lib.rs`: mpg123, LGPL 2.1; соседние
> W3-B056/B057/B059 — та же серия libmpg). Содержимое не переписывалось;
> если нужен именно `sys_con.c` — это отдельный батч.

## Что было сломано/отсутствовало

- `Cargo.toml` — отсутствовал (поэтому центральный тест батч пропускал).
- `SUMMARY.md` — отсутствовал.
- `src/lib.rs` — код рабочий, правок логики не потребовалось:
  `cargo test` сразу зелёный (7 passed; 0 failed).

## API counts (verbatim)

| Сущность | C | Rust | Статус |
|---|---|---|---|
| Branch-таблицы `tab0,1,2,3,5,6,7,8,9,10,11,12,13,15,16,24,c0,c1` | 18 | 18 (`TAB0`…`TAB_C1`), дословно = C (проверено программно по `huffman.h`) | REAL |
| `struct newhuff` | 1 (`linbits`, `*table`) | 1 `NewHuff { linbits: u32, table: &'static [i16] }` | REAL |
| `ht[]` | 32 записи (слоты 4, 14 → `tab0`; `tab4`/`tab14` в C нет) | 32 `HT: [NewHuff; 32]`, те же алиасы | REAL |
| `htc[]` | 2 записи | 2 `HTC: [NewHuff; 2]` | REAL |
| `BITSHIFT` (`getbits.h`, LP64) | `(sizeof(long)-1)*8` = 56 | 1 `pub const BITSHIFT: i32` = 56 (через `size_of::<i64>()`) | REAL |
| Публичные константы | — | 21 `pub const` (18 таблиц + `HT` + `HTC` + `BITSHIFT`) | REAL |
| Публичные структуры | 1 (`newhuff`) в C | 3 `pub struct` (`BitReader`, `NewHuff`, `Count1`) | REAL + dedup (см. NEEDS) |
| Публичные функции/методы | — (хелперы инлайн в `layer3.c`) | 15 `pub fn`: 6 свободных (`ht_select`, `htc_select`, `decode_codeword`, `decode_component`, `decode_pair`, `decode_count1`) + 7 методов `BitReader` + 2 метода `NewHuff` | REAL |
| Stub / `todo!` / `unimplemented!` | — | 0 | — |

Длины таблиц (C = Rust): tab0=1, tab1=7, tab2=17, tab3=17, tab5=31,
tab6=31, tab7=71, tab8=71, tab9=71, tab10=127, tab11=127, tab12=127,
tab13=511, tab15=511, tab16=511, tab24=511, tab_c0=31, tab_c1=31.

## API

- `BitReader<'a>` — локальный MSB-first ридер (`mask: i64`, `num: i32`,
  `part2remain: i32`): `new`, `from_bit_position` (реплика инициализации
  `III_dequantize_sample`), `refresh` (`REFRESH_MASK`),
  `next_bit_is_one`, `consume_bit`, `bit_position`, `finish`.
- `NewHuff`, `HT[32]`, `HTC[2]`, `ht_select(sel) -> Option<&NewHuff>`,
  `htc_select(sel) -> Option<&NewHuff>` (`linbits` для tab16:
  1,2,3,4,6,8,10,13; для tab24: 4,5,6,7,8,9,11,13).
- `decode_codeword(reader, table) -> i16` — обход branch-дерева;
  `decode_component(reader, h, comp) -> i32` — escape при `comp==15`
  и знаковый бит; `decode_pair` / `NewHuff::decode_pair` — пара
  big_values; `decode_count1` / `NewHuff::decode_count1` → `Count1`
  (4 знаковых квадранта + флаг `completed` по `part2remain + num <= 0`).

## Тесты

`cargo test` в `batches/W3-B058/`: **7 passed; 0 failed; 0 ignored**
(в `src/lib.rs`, `#[cfg(test)]`), doc-tests 0 passed. Покрыты: длины/
споты таблиц, мэппинг `ht`/`htc` (включая слоты 4/14 → `TAB0`),
`decode_pair` по tab1/tab0, escape+знак с `linbits=2` (tab16),
count1 по tab_c1, `refresh`/`finish`, `from_bit_position`.

## NEEDS

- **DEDUP `BitReader`:** локальный stand-in состояния
  `getbits.h`/`layer3.c` (`wordpointer`, `bitindex`, `mask`, `num`,
  `part2remain`); при мерже батчей libmpg заменить общим типом
  (W3-B057 уже даёт `GetbitsFrame`/`refresh_mask`).
- **Чтение за концом потока:** в C — UB/padding буфера; здесь
  подставляются нули (`unwrap_or(&0)`) — как C-поведение на
  zero-padded буфере, за границей среза молча нули, не panic
  (кроме `decode_codeword`: индекс за концом таблицы — panic среза
  вместо C OOB-чтения).
- **LP64:** `BITSHIFT` зафиксирован через `i64`; на ILP32-платформах
  у C `long`=32 бита → `BITSHIFT`=24, в Rust останется 56. Для
  целевой Linux LP64 совпадает с C.
- Правки вне `batches/W3-B058/` не делались; `target/` и `Cargo.lock`
  после проверки удалены.
