//! Порт `xash3d/mainui/miniutl/ipv6text.c` (377) + `ipv6text.h` (54) — PASS 1.
//!
//! Соответствие C → Rust:
//! - `IPv6IPToString(char*, ip)`       → [`ipv6_ip_to_string`] (+ алиас [`IPv6IPToString`]):
//!   вместо выходного буфера возвращается `String` (без завершающего `\0`).
//! - `IPv6AddrToString(char*, ip, port, scope)` → [`ipv6_addr_to_string`] (+ алиас
//!   [`IPv6AddrToString`]): `"[<ip>%<scope>]:<port>"`, scope — только если ненулевой,
//!   порт пишется всегда.
//! - `ParseIPv6Addr(text, pOutIP, pOutPort, pOutScope)` → [`parse_ipv6_addr`] /
//!   [`parse_ipv6_addr_bytes`] (+ алиас [`ParseIPv6Addr`]): та же сигнатура по смыслу
//!   (`pOutPort`/`pOutScope` — `Option<&mut _>`), `pOutIP` обязан быть ≥16 байт.
//! - `ParseIPv6Addr_IsSpace` (в C не-static, хотя в .h не объявлена) →
//!   [`parse_ipv6_addr_is_space`] (+ алиас [`ParseIPv6Addr_IsSpace`]).
//! - константы → [`K_NCCH_MAX_IPV6_ADDR_STRING_WITHOUT_PORT`] /
//!   [`K_NCCH_MAX_IPV6_ADDR_STRING_WITH_PORT`] (+ алиасы с исходными именами).
//!
//! Внешних типов/зависимостей нет (ZERO deps): только `u8/i32/u32/bool` и
//! локальная структура результата [`ParsedIpv6Addr`] — dedup не требуется.
//!
//! Сохранённые квирки оригинала (не «исправлены»):
//! - Формат: сжимается только самый длинный (левый при равенстве) прогон нулей
//!   длиной ≥2; одиночный 0 никогда не сжимается. Ручной hex как в C.
//! - Scope форматируется как десятичный `u32` (в C — `snprintf("%d", scope)` с
//!   `uint32_t`: формально mismatch; заголовок обещает `%4294967295`, т.е. unsigned).
//! - Парсинг: пробел — только `' '` и `'\t'` (newline НЕ пробел, в т.ч. `\n` в начале/
//!   в конце ломает парсинг). Ведущий/хвостовой пробел вокруг — ок, внутри — нет.
//! - Квады: 1–4 hex-цифры, `::` не более одного раза, IPv4-вкрапления (`::ffff:1.2.3.4`)
//!   не поддерживаются (точка уезжает в порт-разделитель и парсинг падает на цифрах).
//! - Разделитель порта: один из `':' '#' '.' 'p' 'P'` (проверяется ПЕРВЫМ) или — после
//!   пробела — слово `port` (lowercase, case-sensitive) с необязательным пробелом.
//!   Поэтому `::1port80` падает (`'p'` съеден, дальше `dec('o') < 0`), а `::1 port80` — ок.
//! - Неоднозначный `:` при наличии `::` трактуется как квад, не порт:
//!   `::1:8080` — это адрес `::1:8080` без порта. А без `::` на заполненном адресе
//!   `1:2:3:4:5:6:7:8:9` — порт `9` (и `...:12345` — порт 12345).
//! - Квирк `1:::2`: после `::` точка встанет на третий `:`; цикл выходит по
//!   `bQuadMustFollow=false`, адрес — `1::`, а оставшийся `:` — разделитель порта `2`.
//! - Scope: `%<decimal>`; переполнение `u32` молча заворачивается (C unsigned wrap),
//!   используется `wrapping_mul/add`. `scope` пишется в выход при разборе даже если
//!   последующий парсинг порта/скобки упадёт (в C запись тоже до этих проверок);
//!   без `%` пишется `0`, если выход запросили.
//! - Порт: десятичный, проверка `> 0xffff` — после каждой цифры (в т.ч. последней);
//!   ведущие нули разрешены (`00080` → 80). Порт есть, а `pOutPort == NULL` → `false`.
//!   Порта нет и выход запрошен → `*pOutPort = -1`.
//! - `[...]` должны быть закрыты `]`; без открывающей скобки `]` запрещён.
//!   Scope+порт через `:` работают только в скобках: `::1%5:80` падает на `:`
//!   внутри разбора scope. Пробелы после `[` и перед `]` разрешены.
//! - Байт `\0` — терминатор строки (как в C `char*`): всё после него игнорируется.

/// Макс. длина строки IPv6 без порта, со скобкой/scope, включая `\0` (заголовок C).
pub const K_NCCH_MAX_IPV6_ADDR_STRING_WITHOUT_PORT: i32 = 51;
/// Макс. длина строки IPv6 с портом, включая `\0` (заголовок C).
pub const K_NCCH_MAX_IPV6_ADDR_STRING_WITH_PORT: i32 = 59;

/// Алиас исходного имени из `ipv6text.h`.
#[allow(non_upper_case_globals)]
pub const k_ncchMaxIPV6AddrStringWithoutPort: i32 = K_NCCH_MAX_IPV6_ADDR_STRING_WITHOUT_PORT;
/// Алиас исходного имени из `ipv6text.h`.
#[allow(non_upper_case_globals)]
pub const k_ncchMaxIPV6AddrStringWithPort: i32 = K_NCCH_MAX_IPV6_ADDR_STRING_WITH_PORT;

/// Hex-цифра → значение, иначе `-1`. Аналог static `ParseIPv6Addr_HexDigitVal` в C.
pub fn hex_digit_val(c: u8) -> i32 {
    if c.is_ascii_digit() {
        (c - b'0') as i32
    } else if (b'a'..=b'f').contains(&c) {
        (c - (b'a' - 0xa)) as i32
    } else if (b'A'..=b'F').contains(&c) {
        (c - (b'A' - 0xa)) as i32
    } else {
        -1
    }
}

/// Десятичная цифра → значение, иначе `-1`. Аналог static `ParseIPv6Addr_DecimalDigitVal` в C.
pub fn decimal_digit_val(c: u8) -> i32 {
    if c.is_ascii_digit() {
        (c - b'0') as i32
    } else {
        -1
    }
}

/// Пробел для парсера: только `' '` и `'\t'` (newline намеренно не считается).
/// Аналог `ParseIPv6Addr_IsSpace` в C.
pub fn parse_ipv6_addr_is_space(c: u8) -> bool {
    c == b' ' || c == b'\t'
}

/// Алиас исходного имени из `ipv6text.c`.
#[allow(non_snake_case)]
pub fn ParseIPv6Addr_IsSpace(c: u8) -> bool {
    parse_ipv6_addr_is_space(c)
}

/// Формат IPv6-адреса (16 байт, RFC5952): самый длинный левый прогон нулей ≥2 → `::`.
/// Аналог `IPv6IPToString` в C; вместо буфера возвращает `String`.
/// Паника, если `ip.len() != 16` (в C это precondition на буфер).
pub fn ipv6_ip_to_string(ip: &[u8]) -> String {
    assert_eq!(ip.len(), 16, "IPv6 address must be 16 bytes");
    const HEX: &[u8; 16] = b"0123456789abcdef";

    // Find the longest run of consecutive zero quads (leftmost on tie, at least 2).
    let mut idx_longest_run_start: i32 = -1;
    let mut n_longest_run: i32 = 1;
    let mut n_current_run: i32 = 0;
    for idx_quad in 0..8i32 {
        if ip[(idx_quad * 2) as usize] != 0 || ip[(idx_quad * 2 + 1) as usize] != 0 {
            n_current_run = 0;
        } else {
            n_current_run += 1;
            if n_current_run > n_longest_run {
                n_longest_run = n_current_run;
                idx_longest_run_start = idx_quad - n_current_run + 1;
            }
        }
    }

    let mut out = String::with_capacity(K_NCCH_MAX_IPV6_ADDR_STRING_WITHOUT_PORT as usize);
    let mut idx_quad: i32 = 0;
    let mut b_need_colon = false;
    while idx_quad < 8 {
        if idx_quad == idx_longest_run_start {
            out.push(':');
            out.push(':');
            b_need_colon = false;
            idx_quad += n_longest_run;
        } else {
            if b_need_colon {
                out.push(':');
            }
            b_need_colon = true;
            let quad = ((ip[(idx_quad * 2) as usize] as u32) << 8) | ip[(idx_quad * 2 + 1) as usize] as u32;
            // Manual lowercase hex, leading zeros omitted (least significant always printed).
            if quad >= 0x0010 {
                if quad >= 0x0100 {
                    if quad >= 0x1000 {
                        out.push(HEX[(quad >> 12) as usize] as char);
                    }
                    out.push(HEX[((quad >> 8) & 0xf) as usize] as char);
                }
                out.push(HEX[((quad >> 4) & 0xf) as usize] as char);
            }
            out.push(HEX[(quad & 0xf) as usize] as char);
            idx_quad += 1;
        }
    }
    out
}

/// Алиас исходного имени из `ipv6text.c` (возвращает `String` вместо буфера).
#[allow(non_snake_case)]
pub fn IPv6IPToString(ip: &[u8]) -> String {
    ipv6_ip_to_string(ip)
}

/// Формат `[<ip>%<scope>]:<port>`. Scope печатается только если ненулевой,
/// порт — всегда. Аналог `IPv6AddrToString` в C; вместо буфера — `String`.
/// Паника, если `ip.len() != 16`.
pub fn ipv6_addr_to_string(ip: &[u8], port: u16, scope: u32) -> String {
    let mut out = String::with_capacity(K_NCCH_MAX_IPV6_ADDR_STRING_WITH_PORT as usize);
    out.push('[');
    out.push_str(&ipv6_ip_to_string(ip));
    if scope != 0 {
        out.push('%');
        out.push_str(&scope.to_string());
    }
    out.push_str("]:");
    out.push_str(&port.to_string());
    out
}

/// Алиас исходного имени из `ipv6text.c` (возвращает `String` вместо буфера).
#[allow(non_snake_case)]
pub fn IPv6AddrToString(ip: &[u8], port: u16, scope: u32) -> String {
    ipv6_addr_to_string(ip, port, scope)
}

/// Результат удобного парсинга: `port == -1`, если порт не указан (как в C при
/// запрошенном `pOutPort`); `scope == 0`, если `%` не было.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedIpv6Addr {
    pub ip: [u8; 16],
    /// Порт в host byte order, `-1` если не указан.
    pub port: i32,
    pub scope: u32,
}

/// Алиас с исходным написанием акронима.
#[allow(non_camel_case_types)]
pub type ParsedIPv6Addr = ParsedIpv6Addr;

impl ParsedIpv6Addr {
    /// Распарсить строку (байты), порт обязателен к принятию (как `pOutPort != NULL`).
    pub fn parse_bytes(text: &[u8]) -> Option<Self> {
        let mut ip = [0u8; 16];
        let mut port: i32 = -1;
        let mut scope: u32 = 0;
        if parse_ipv6_addr_bytes(text, &mut ip, Some(&mut port), Some(&mut scope)) {
            Some(Self { ip, port, scope })
        } else {
            None
        }
    }

    /// Распарсить `&str` (байты; встроенный `\0` действует как терминатор C-строки).
    pub fn parse(text: &str) -> Option<Self> {
        Self::parse_bytes(text.as_bytes())
    }
}

/// Парсинг байтов как C-`char*` (байт `\0`/конец = терминатор).
/// `out_ip` — первые 16 байт; если короче — `false` (в C это UB-precondition,
/// здесь безопасная проверка). Возвращает `true` при успешном разборе;
/// побочные записи в `out_ip`/`out_scope` происходят по ходу разбора, как в C.
pub fn parse_ipv6_addr_bytes(
    text: &[u8],
    out_ip: &mut [u8],
    out_port: Option<&mut i32>,
    out_scope: Option<&mut u32>,
) -> bool {
    if out_ip.len() < 16 {
        return false;
    }
    let out_ip = &mut out_ip[..16];
    // Байт по индексу; за концом — 0 (C читает завершающий '\0').
    let get = |i: usize| text.get(i).copied().unwrap_or(0);

    let mut psz_text = 0usize;
    while parse_ipv6_addr_is_space(get(psz_text)) {
        psz_text += 1;
    }
    let mut s = psz_text;

    // Skip opening bracket, if present.
    if get(s) == b'[' {
        s += 1;
        while parse_ipv6_addr_is_space(get(s)) {
            s += 1;
        }
    }

    // Special case for leading "::".
    let mut b_quad_must_follow = true;
    let mut d = 0usize; // индекс в out_ip (pOutIP + d)
    let mut p_zero_fill: Option<usize> = None;
    if get(s) == b':' && get(s + 1) == b':' {
        p_zero_fill = Some(d);
        s += 2;
        b_quad_must_follow = false;
    }

    // Parse quads until we get to the end.
    loop {
        let quad_digit = hex_digit_val(get(s));
        if quad_digit < 0 {
            if b_quad_must_follow {
                return false;
            }
            break;
        }
        // No room for more quads?
        if d >= 16 {
            return false;
        }
        s += 1;
        let mut quad = quad_digit;
        // Up to three additional hex characters (в C вложенные проверки — эквивалентно).
        for _ in 0..3 {
            let nd = hex_digit_val(get(s));
            if nd < 0 {
                break;
            }
            quad = (quad << 4) | nd;
            s += 1;
        }
        out_ip[d] = (quad >> 8) as u8;
        out_ip[d + 1] = (quad & 0xff) as u8;
        d += 2;

        // Only valid character for the IP portion is a colon.
        if get(s) != b':' {
            break;
        }
        if get(s + 1) == b':' {
            // Compressed zeros: eat '::', only one such range allowed.
            s += 2;
            if p_zero_fill.is_some() {
                return false;
            }
            p_zero_fill = Some(d);
            b_quad_must_follow = false;
        } else {
            // Full IP without compressed zeros: ':' would be an unambiguous port
            // separator — stop here and leave ':' for the port logic below.
            if p_zero_fill.is_none() && d >= 16 {
                break;
            }
            s += 1;
            b_quad_must_follow = true;
        }
    }

    // End of the IP. Compressed zeros?
    if let Some(zero_fill) = p_zero_fill {
        let n_zeros = 16i64 - d as i64; // pEndIP - d
        if n_zeros <= 0 {
            return false;
        }
        let n_zeros = n_zeros as usize;
        // memmove(pZeroFill+nZeros, pZeroFill, d-pZeroFill); memset(pZeroFill, 0, nZeros)
        out_ip.copy_within(zero_fill..d, zero_fill + n_zeros);
        out_ip[zero_fill..zero_fill + n_zeros].fill(0);
    } else if d != 16 {
        return false;
    }

    // Scope "%<decimal>" (u32 wrap on overflow, as in C).
    if get(s) == b'%' {
        s += 1;
        let first = decimal_digit_val(get(s));
        if first < 0 {
            return false;
        }
        let mut un_scope = first as u32;
        loop {
            s += 1;
            if get(s) == 0 || get(s) == b']' || parse_ipv6_addr_is_space(get(s)) {
                break;
            }
            let digit = decimal_digit_val(get(s));
            if digit < 0 {
                return false;
            }
            un_scope = un_scope.wrapping_mul(10).wrapping_add(digit as u32);
        }
        if let Some(out) = out_scope {
            *out = un_scope;
        }
    } else if let Some(out) = out_scope {
        *out = 0;
    }

    // Started with '[' => next non-space char MUST be ']'.
    // (В C проверка — по `*pszText` после сдвига ведущего пробела, т.е. get(psz_text).)
    if get(psz_text) == b'[' {
        while parse_ipv6_addr_is_space(get(s)) {
            s += 1;
        }
        if get(s) != b']' {
            return false;
        }
        s += 1;
    }

    // Port separator: ':' '#' '.' 'p' 'P' — checked first; otherwise trailing
    // whitespace, end-of-string (no port), or the word "port".
    if matches!(get(s), b':' | b'#' | b'.' | b'p' | b'P') {
        s += 1;
    } else {
        while parse_ipv6_addr_is_space(get(s)) {
            s += 1;
        }
        if get(s) == 0 {
            if let Some(out) = out_port {
                *out = -1;
            }
            return true;
        }
        if text.get(s..s + 4) == Some(b"port".as_slice()) {
            s += 4;
            while parse_ipv6_addr_is_space(get(s)) {
                s += 1;
            }
        } else {
            return false;
        }
    }

    // A port is present: if the caller didn't ask for it, that's a failure.
    let out_port = match out_port {
        Some(p) => p,
        None => return false,
    };

    // Parse port number; range-check after every digit (as in C).
    let first = decimal_digit_val(get(s));
    if first < 0 {
        return false;
    }
    let mut n_port = first;
    loop {
        s += 1;
        if get(s) == 0 || parse_ipv6_addr_is_space(get(s)) {
            break;
        }
        let digit = decimal_digit_val(get(s));
        if digit < 0 {
            return false;
        }
        n_port = n_port * 10 + digit;
        if n_port > 0xffff {
            return false;
        }
    }

    // Consume trailing whitespace; confirm nothing else remains.
    while parse_ipv6_addr_is_space(get(s)) {
        s += 1;
    }
    if get(s) != 0 {
        return false;
    }

    *out_port = n_port;
    true
}

/// Парсинг `&str` с семантикой C-`char*` (см. [`parse_ipv6_addr_bytes`]).
/// Аналог `ParseIPv6Addr` в C.
pub fn parse_ipv6_addr(
    text: &str,
    out_ip: &mut [u8],
    out_port: Option<&mut i32>,
    out_scope: Option<&mut u32>,
) -> bool {
    parse_ipv6_addr_bytes(text.as_bytes(), out_ip, out_port, out_scope)
}

/// Алиас исходного имени из `ipv6text.c` (принимает `&str`).
#[allow(non_snake_case)]
pub fn ParseIPv6Addr(
    text: &str,
    out_ip: &mut [u8],
    out_port: Option<&mut i32>,
    out_scope: Option<&mut u32>,
) -> bool {
    parse_ipv6_addr_bytes(text.as_bytes(), out_ip, out_port, out_scope)
}

/// Удобная обёртка: `Some(ParsedIpv6Addr)` при успехе, `None` при провале.
pub fn parse_ipv6_addr_simple(text: &str) -> Option<ParsedIpv6Addr> {
    ParsedIpv6Addr::parse(text)
}

/// Удобная обёртка для байтов: `Some(ParsedIpv6Addr)` при успехе, `None` при провале.
pub fn parse_ipv6_addr_simple_bytes(text: &[u8]) -> Option<ParsedIpv6Addr> {
    ParsedIpv6Addr::parse_bytes(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(quads: [u16; 8]) -> [u8; 16] {
        let mut out = [0u8; 16];
        for (i, q) in quads.iter().enumerate() {
            out[i * 2] = (q >> 8) as u8;
            out[i * 2 + 1] = (q & 0xff) as u8;
        }
        out
    }

    fn ok(text: &str) -> ([u8; 16], i32, u32) {
        let mut out = [0u8; 16];
        let mut port = -999;
        let mut scope = 999;
        assert!(parse_ipv6_addr(text, &mut out, Some(&mut port), Some(&mut scope)), "parse {text:?}");
        (out, port, scope)
    }

    /// `true` — парсинг упал, как ожидается.
    fn bad(text: &str) -> bool {
        let mut out = [0u8; 16];
        let mut port = -999;
        let mut scope = 999;
        !parse_ipv6_addr(text, &mut out, Some(&mut port), Some(&mut scope))
    }

    // ---- formatting ----

    #[test]
    fn fmt_runs() {
        assert_eq!(ipv6_ip_to_string(&ip([0, 0, 0, 0, 0, 0, 0, 0])), "::");
        assert_eq!(ipv6_ip_to_string(&ip([0, 0, 0, 0, 0, 0, 0, 1])), "::1");
        assert_eq!(ipv6_ip_to_string(&ip([1, 0, 0, 0, 0, 0, 0, 0])), "1::");
        // Single zero must not be compressed.
        assert_eq!(ipv6_ip_to_string(&ip([1, 0, 1, 1, 1, 1, 1, 1])), "1:0:1:1:1:1:1:1");
        // Tie: leftmost run wins.
        assert_eq!(ipv6_ip_to_string(&ip([0, 0, 1, 0, 0, 2, 3, 4])), "::1:0:0:2:3:4");
        // Longer later run wins over shorter earlier one... here earlier is longer:
        assert_eq!(ipv6_ip_to_string(&ip([1, 0, 0, 0, 2, 0, 0, 3])), "1::2:0:0:3");
        assert_eq!(ipv6_ip_to_string(&ip([1, 0, 0, 2, 0, 0, 0, 3])), "1:0:0:2::3");
        // No compression, lowercase, leading zeros omitted.
        assert_eq!(
            ipv6_ip_to_string(&ip([0x0123, 0x4567, 0x89ab, 0xcdef, 0x0123, 0x4567, 0x89ab, 0xcdef])),
            "123:4567:89ab:cdef:123:4567:89ab:cdef"
        );
        assert_eq!(ipv6_ip_to_string(&ip([0, 0, 0, 0x10, 0x100, 0x1000, 0xffff, 0])), "::10:100:1000:ffff:0");
        // C-faithful alias.
        assert_eq!(IPv6IPToString(&ip([0, 0, 0, 0, 0, 0, 0, 1])), "::1");
    }

    #[test]
    fn fmt_addr_port_scope() {
        assert_eq!(ipv6_addr_to_string(&ip([0, 0, 0, 0, 0, 0, 0, 1]), 8080, 0), "[::1]:8080");
        assert_eq!(ipv6_addr_to_string(&ip([0, 0, 0, 0, 0, 0, 0, 1]), 8080, 5), "[::1%5]:8080");
        assert_eq!(ipv6_addr_to_string(&ip([0, 0, 0, 0, 0, 0, 0, 1]), 0, u32::MAX), "[::1%4294967295]:0");
        assert_eq!(IPv6AddrToString(&ip([0x1234, 0, 0, 0, 0, 0, 0, 0]), 12345, 0), "[1234::]:12345");
    }

    #[test]
    fn is_space_only_space_and_tab() {
        assert!(parse_ipv6_addr_is_space(b' '));
        assert!(parse_ipv6_addr_is_space(b'\t'));
        assert!(!parse_ipv6_addr_is_space(b'\n'));
        assert!(!parse_ipv6_addr_is_space(b'\r'));
        assert!(ParseIPv6Addr_IsSpace(b' '));
    }

    // ---- parsing: success ----

    #[test]
    fn parse_basic() {
        assert_eq!(ok("::"), ([0u8; 16], -1, 0));
        assert_eq!(ok("::1"), (ip([0, 0, 0, 0, 0, 0, 0, 1]), -1, 0));
        assert_eq!(ok("1::"), (ip([1, 0, 0, 0, 0, 0, 0, 0]), -1, 0));
        assert_eq!(ok("1::2:3"), (ip([1, 0, 0, 0, 0, 0, 2, 3]), -1, 0));
        assert_eq!(ok("1:2:3:4:5:6:7:8"), (ip([1, 2, 3, 4, 5, 6, 7, 8]), -1, 0));
        assert_eq!(ok("ABCD::EF"), (ip([0xabcd, 0, 0, 0, 0, 0, 0, 0xef]), -1, 0));
        assert_eq!(ok(" \t::1\t"), (ip([0, 0, 0, 0, 0, 0, 0, 1]), -1, 0));
        assert_eq!(ok("[::1]"), (ip([0, 0, 0, 0, 0, 0, 0, 1]), -1, 0));
        assert_eq!(ok("[ ::1 ]"), (ip([0, 0, 0, 0, 0, 0, 0, 1]), -1, 0));
        assert_eq!(ok(" [::1]:80 "), (ip([0, 0, 0, 0, 0, 0, 0, 1]), 80, 0));
    }

    #[test]
    fn parse_ports() {
        let ip1 = ip([0, 0, 0, 0, 0, 0, 0, 1]);
        assert_eq!(ok("[::1]:8080"), (ip1, 8080, 0));
        assert_eq!(ok("[::1]#8080"), (ip1, 8080, 0));
        assert_eq!(ok("[::1].8080"), (ip1, 8080, 0));
        assert_eq!(ok("[::1]p8080"), (ip1, 8080, 0));
        assert_eq!(ok("[::1]P8080"), (ip1, 8080, 0));
        assert_eq!(ok("::1p80"), (ip1, 80, 0));
        assert_eq!(ok("::1P80"), (ip1, 80, 0));
        assert_eq!(ok("::1#80"), (ip1, 80, 0));
        assert_eq!(ok("::1.80"), (ip1, 80, 0));
        assert_eq!(ok("::1 port 80"), (ip1, 80, 0));
        assert_eq!(ok("::1 port80"), (ip1, 80, 0));
        assert_eq!(ok("::1\tport\t80"), (ip1, 80, 0));
        assert_eq!(ok("[::1]:00080"), (ip1, 80, 0));
        assert_eq!(ok("[::1]:65535"), (ip1, 65535, 0));
        assert_eq!(ok("[::1]:0"), (ip1, 0, 0));
        // No '::': ':' on a full address is the unambiguous port separator.
        assert_eq!(ok("1:2:3:4:5:6:7:8:12345"), (ip([1, 2, 3, 4, 5, 6, 7, 8]), 12345, 0));
        assert_eq!(ok("1:2:3:4:5:6:7:8#80"), (ip([1, 2, 3, 4, 5, 6, 7, 8]), 80, 0));
        // Quirk: same path makes "...:9" a port, not a 9th quad.
        assert_eq!(ok("1:2:3:4:5:6:7:8:9"), (ip([1, 2, 3, 4, 5, 6, 7, 8]), 9, 0));
        // With '::' the ':' is a quad separator, so this is an address, no port.
        assert_eq!(ok("::1:8080"), (ip([0, 0, 0, 0, 0, 0, 0x1, 0x8080]), -1, 0));
        // Quirk: "1:::2" -> address 1::, port 2.
        assert_eq!(ok("1:::2"), (ip([1, 0, 0, 0, 0, 0, 0, 0]), 2, 0));
    }

    #[test]
    fn parse_scope() {
        let ip1 = ip([0, 0, 0, 0, 0, 0, 0, 1]);
        assert_eq!(ok("::1%5"), (ip1, -1, 5));
        assert_eq!(ok("[::1%5]:80"), (ip1, 80, 5));
        assert_eq!(ok("[::1%5]"), (ip1, -1, 5));
        assert_eq!(ok("[::1%4294967295]:80"), (ip1, 80, u32::MAX));
        // C u32 wrap: 4294967296 wraps to 0, no error.
        assert_eq!(ok("[::1%4294967296]:80"), (ip1, 80, 0));
    }

    #[test]
    fn parse_optional_outs_and_side_effects() {
        // Port present but out_port is None => false (C behaviour).
        let mut out = [0u8; 16];
        assert!(!parse_ipv6_addr("[::1]:80", &mut out, None, None));
        assert!(!ParseIPv6Addr("[::1]:80", &mut out, None, None));
        // No port, out_port None => true.
        assert!(parse_ipv6_addr("::1", &mut out, None, None));
        // Scope is written before later failure (bracket/port stage) — as in C.
        let mut scope = 999u32;
        assert!(!parse_ipv6_addr("[::1%3]:80", &mut out, None, Some(&mut scope)));
        assert_eq!(scope, 3);
        // No '%': scope out is zeroed when requested.
        let mut scope2 = 999u32;
        assert!(parse_ipv6_addr("::1", &mut out, None, Some(&mut scope2)));
        assert_eq!(scope2, 0);
        // Short out_ip slice => false (safe deviation from C UB precondition).
        let mut short = [0u8; 15];
        assert!(!parse_ipv6_addr_bytes(b"::1", &mut short, None, None));
    }

    #[test]
    fn parse_nul_terminates() {
        let mut out = [0u8; 16];
        let mut port = -999;
        assert!(parse_ipv6_addr_bytes(b"::1\0junk", &mut out, Some(&mut port), None));
        assert_eq!(port, -1);
        assert_eq!(out, ip([0, 0, 0, 0, 0, 0, 0, 1]));
    }

    #[test]
    fn parse_simple_wrapper_and_roundtrip() {
        let p = parse_ipv6_addr_simple("[::1%5]:80").unwrap();
        assert_eq!(p, ParsedIpv6Addr { ip: ip([0, 0, 0, 0, 0, 0, 0, 1]), port: 80, scope: 5 });
        assert_eq!(ParsedIpv6Addr::parse("::").unwrap().port, -1);
        assert_eq!(parse_ipv6_addr_simple("nope"), None);
        for a in [ip([0, 0, 0, 0, 0, 0, 0, 0]), ip([1, 0, 0, 2, 0, 0, 0, 3]), ip([0xabcd, 1, 2, 3, 4, 5, 6, 7])] {
            let s = ipv6_addr_to_string(&a, 12345, 7);
            let back = parse_ipv6_addr_simple(&s).unwrap();
            assert_eq!(back.ip, a, "{s}");
            assert_eq!((back.port, back.scope), (12345, 7), "{s}");
        }
    }

    // ---- parsing: failure ----

    #[test]
    fn parse_failures() {
        for s in [
            "", " ", ":", ":::", "[]", "[::1", "::1]", "[::1]junk",
            "1:2:3", // too few quads without '::'
            "12345::", // quad longer than 4 hex digits
            "1::2::3", "1::2::", // two '::'
            "::1:", "1:2:3:4:5:6:7:", "1:2:3:4:5:6:7:8:", // trailing single ':'
            "1:2:3:4:5:6:7:8:9:10", // second ':' after port start
            "1:2:3:4:5:6:7:8:65536", // port overflow (checked at last digit)
            "[::1]:65536", "[::1]:999999", "[::1]:", "[::1]p", "::1 port",
            "::1 junk", "::1\n", "\n::1", "::1\r", // newline is not space
            "::1 PORT80", // 'port' word is lowercase-only here (after space)
            "::1port80", // 'p' separator consumed, then dec('o') fails
            "::1 port80extra",
            "::ffff:192.168.0.1", // embedded IPv4 unsupported
            "::g", "g::1", "12 34::",
            "::1%", "::1%x", "::1%5:80", // % with colon-port unbracketed
            "[::1%5:80]", "::1%5x",
            "1:2:3:4:5:6:7:8:9x",
        ] {
            assert!(bad(s), "expected failure: {s:?}");
        }
    }
}
