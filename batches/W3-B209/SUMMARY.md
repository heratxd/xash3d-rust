# W3-B209 — ipv6text.c/.h → Rust (PASS 1)

Источник: `xash3d/mainui/miniutl/ipv6text.c` (377 строк) + `ipv6text.h` (54).
Крейт: `w3_b209`, edition 2021, ZERO deps, только `src/lib.rs` (std).

## API done (REAL, не stub)

| C | Rust | Примечание |
|---|------|-----------|
| `k_ncchMaxIPV6AddrStringWithoutPort = 51` | `K_NCCH_MAX_IPV6_ADDR_STRING_WITHOUT_PORT: i32` (+ алиас с исходным именем) | как в .h |
| `k_ncchMaxIPV6AddrStringWithPort = 59` | `K_NCCH_MAX_IPV6_ADDR_STRING_WITH_PORT: i32` (+ алиас) | как в .h |
| `IPv6IPToString(char*, ip)` | `ipv6_ip_to_string(&[u8]) -> String` (+ `IPv6IPToString`) | буфер → `String`; паника при `len != 16` |
| `IPv6AddrToString(char*, ip, port: u16, scope: u32)` | `ipv6_addr_to_string(&[u8], u16, u32) -> String` (+ `IPv6AddrToString`) | `[ip%scope]:port`, scope только если != 0, порт всегда |
| `ParseIPv6Addr(text, pOutIP, pOutPort, pOutScope) -> bool` | `parse_ipv6_addr(&str, &mut [u8], Option<&mut i32>, Option<&mut u32>) -> bool` (+ `ParseIPv6Addr`) | `pOutIP` — первые 16 байт |
| (helper) | `parse_ipv6_addr_bytes(&[u8], …) -> bool` | байтовая версия, семантика C-`char*` (`\0` = терминатор) |
| `ParseIPv6Addr_IsSpace(char)` (не-static в .c) | `parse_ipv6_addr_is_space(u8) -> bool` (+ `ParseIPv6Addr_IsSpace`) | только `' '` и `'\t'` |
| static `HexDigitVal` / `DecimalDigitVal` | `pub fn hex_digit_val(u8) -> i32` / `decimal_digit_val(u8) -> i32` | `-1` при нецифре |
| — (удобство) | `ParsedIpv6Addr { ip: [u8;16], port: i32, scope: u32 }`, `ParsedIpv6Addr::parse/parse_bytes`, `parse_ipv6_addr_simple(_bytes)` | `port == -1` если не указан |

Dep-типов нет: только примитивы + локальный `ParsedIpv6Addr` — пометка dedup не нужна.

## Семантика (faithful, включая квирки C)

- Формат: сжимается только самый длинный (левый при ничьей) прогон нулей длиной ≥2
  в `::`; одиночный `0` не сжимается; hex строчный, ведущие нули опускаются (ручной
  алгоритм 1:1 как в C, не `Ipv6Addr::Display`).
- Scope при форматировании — десятичный `u32`. Отступление от буквы C: там
  `snprintf("%d", scope)` с `uint32_t` (формальный UB/mismatch); заголовок обещает
  `%4294967295`, поэтому выбран unsigned-вариант (для scope ≤ `i32::MAX` совпадает).
- Парсинг 1:1 по C, в т.ч.: пробел = только `' '`/`'\t'` (`\n`/`\r` — ошибка);
  квады 1–4 hex; один `::`; IPv4-вкрапления не поддерживаются; скобки вокруг адреса
  опциональны, но если `[` есть — обязателен `]`; пробелы после `[`/перед `]` — ок.
- Порт: разделители `':' '#' '.' 'p' 'P'` проверяются первыми, либо (после пробела)
  слово `port` lowercase; `::1port80` падает, `::1 port80` — ок.
- Двусмысленный `:` при `::` — квад, не порт (`::1:8080` = адрес без порта);
  без `::` на полном адресе `...:8:12345` — порт 12345, `...:8:9` — порт 9.
- Квирк `1:::2` → адрес `1::`, порт `2` (сохранён, есть тест).
- Scope: переполнение `u32` заворачивается (`%4294967296` → 0), ошибок нет;
  запись в `pOutScope` происходит до проверок скобки/порта — при позднем провале
  уже записанное значение остаётся (как в C); без `%` пишется `0`.
- Порт: `> 0xffff` проверяется после каждой цифры (включая последнюю);
  ведущие нули ок. Порт есть + `pOutPort=None` → `false`; порта нет → `*pOutPort = -1`.
- Байт `\0` и конец буфера эквивалентны терминатору C-строки.

## Stub / отличия от C

- Нет: вся логика `ipv6text.c` портирована по-настоящему.
- Буферные сигнатуры (`char* out`) заменены возвратным `String` (Guaranteed fit:
  длина ≤ констант из .h; `\0` не пишется).
- `out_ip` короче 16 байт → `false` вместо C-неопределённого поведения (precondition).

## NEEDS

- Нет. Зависимостей от движка нет; при слиянии ничего не требуется (dedup: пусто).

## Проверка (PASS 1: файлы только)

Юнит-тесты в `src/lib.rs` (`#[cfg(test)]`, 10 тестов): формат (прогоны/ничьи/одиночный
0/`%scope`/порт), парсинг ok (все разделители порта, слово `port`, scope+wrap, скобки,
пробелы, `::`-двусмысленность, квирк `1:::2`, `\0`-терминатор, roundtrip), парсинг fail
(~30 кейсов: пусто, `:::`, два `::`, хвостовой `:`, переполнение порта, newline,
uppercase `PORT`, `::1port80`, IPv4-вкрапление, scope без скобок с портом и др.),
опциональные выходы и побочная запись scope.
