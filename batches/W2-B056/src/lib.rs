//! W2-B056: порт `engine/common/network.c` (Xash3D) в Rust, PASS 1.
//!
//! Что здесь: слой UDP-сети движка — адреса `netadr_t`, разбор/формат
//! адресов (IP, hostname, IPX-строки), loopback-кольца клиент<->сервер,
//! симуляция fakelag/fakeloss, маршрутизация send/recv по типу адреса,
//! конфиг сокетов (NET_OpenIP/NET_Config/NET_GetLocalAddress) и
//! HTTP-загрузчик файлов (fastdl) — вторая половина network.c.
//!
//! Сокеты в C были прямыми вызовами ОС (Winsock/BSD). Здесь они за локальным
//! трейтом [`UdpSocket`] / [`TcpLike`]; реальная реализация поверх
//! `std::net::UdpSocket` — [`StdUdpSocketAdapter`] / [`StdTcpFactory`].
//! Движковые зависимости (cvar'ы, host.realtime, Msg/, Host_Error,
//! файловая система, CL_ProcessFile) — за трейтами [`EngineNet`] /
//! [`HttpFx`] / [`HttpFs`]; список того, что осталось за оркестратором,
//! см. SUMMARY.md (NEEDS).
//!
//! DEDUP(cross-batch): типы, уже живущие в других батчах/шаред-заголовках
//! и подлежащие слиянию в центральный слой, помечены комментариями
//! `// DEDUP:` — не плодить копии при интеграции.
//!
//! Квирки C, сохранённые сознательно (отмечены в коде):
//! - `netadr_t.port` хранится в network byte order (как `sin_port`);
//!   сравнение адресов сравнивает сырое поле.
//! - `NET_CompareAdr`/`NET_CompareBaseAdr` для NA_BROADCAST и NA_UNUSED
//!   попадают в ветку "bad address type" и возвращают false даже для
//!   одинаковых адресов.
//! - числовой хост с битым адресом: `inet_addr` возвращает INADDR_NONE
//!   (255.255.255.255), а `NET_StringToSockaddr` всё равно возвращает 1.
//! - `NET_GetPacket` для loopback игнорирует результат `NET_LagPacket`:
//!   если fakelag доставил созревшее сообщение, перезаписываются буфер и
//!   `net_from`, но функция всё равно возвращает true с loopback-пакетом.
//! - в `NET_GetPacket` успешный recvfrom по IP НЕ проходит через fakelag;
//!   lag применяется только к loopback и к финальному lagpacket(false).
//! - WSAECONNABORTED в таблице ошибок C напечатан как "WSWSAECONNABORTEDAEINTR".

use std::collections::VecDeque;
use std::io::Write;
use std::net::{Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket as StdUdpSocket};

// ============================================================================
// Константы network.c / netchan.h / common.h
// ============================================================================

/// `PORT_ANY` в network.c.
pub const PORT_ANY: i32 = -1;
/// `MAX_LOOPBACK` в network.c.
pub const MAX_LOOPBACK: usize = 4;
/// `MASK_LOOPBACK`.
pub const MASK_LOOPBACK: usize = MAX_LOOPBACK - 1;

// DEDUP(cross-batch): NET_MAX_PAYLOAD — netchan.h (`#define NET_MAX_PAYLOAD 80000`).
pub const NET_MAX_PAYLOAD: usize = 80_000;
/// `PORT_MASTER` (netchan.h).
pub const PORT_MASTER: u16 = 27010;
/// `PORT_CLIENT` (netchan.h).
pub const PORT_CLIENT: u16 = 27005;
/// `PORT_SERVER` (netchan.h).
pub const PORT_SERVER: u16 = 27015;

/// `BUFSIZ` для HTTP (glibc = 8192).
pub const HTTP_BUFSIZ: usize = 8192;

// DEDUP(cross-batch): уровни MsgDev — common.h enum D_INFO..D_NOTE.
pub const D_INFO: i32 = 1;
pub const D_WARN: i32 = 2;
pub const D_ERROR: i32 = 3;
pub const D_NOTE: i32 = 5;

// DEDUP(cross-batch): winsock-коды ошибок (WSA*) — нужны только таблице ниже.
pub const WSAEWOULDBLOCK: i32 = 10035;
pub const WSAECONNRESET: i32 = 10054;
pub const WSAEADDRNOTAVAIL: i32 = 10049;
pub const WSAEAFNOSUPPORT: i32 = 10047;

// ============================================================================
// netsrc_t / netadr_t
// ============================================================================

// DEDUP(cross-batch): netsrc_t — common.h (`NS_CLIENT=0, NS_SERVER, NS_COUNT`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum NetSrc {
    Client = 0,
    Server = 1,
}

impl NetSrc {
    pub const COUNT: usize = 2;
    pub fn index(self) -> usize {
        self as usize
    }
    /// C: `sock ^ 1`.
    pub fn other(self) -> NetSrc {
        match self {
            NetSrc::Client => NetSrc::Server,
            NetSrc::Server => NetSrc::Client,
        }
    }
    pub fn from_index(i: usize) -> Option<NetSrc> {
        match i {
            0 => Some(NetSrc::Client),
            1 => Some(NetSrc::Server),
            _ => None,
        }
    }
}

// DEDUP(cross-batch): netadrtype_t/netadr_t — common/netadr.h.
// Поле `port` — сырое значение как в C (network byte order внутри u16).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum NetAdrType {
    Unused = 0,          // NA_UNUSED
    Loopback = 1,        // NA_LOOPBACK
    Broadcast = 2,       // NA_BROADCAST
    Ip = 3,              // NA_IP
    Ipx = 4,             // NA_IPX
    BroadcastIpx = 5,    // NA_BROADCAST_IPX
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NetAdr {
    pub ty: NetAdrType,
    pub ip: [u8; 4],
    pub ipx: [u8; 10],
    /// Сырое поле порта: хранится в network byte order, как C-`sin_port`.
    pub port: u16,
}

impl Default for NetAdr {
    fn default() -> Self {
        NetAdr {
            ty: NetAdrType::Unused,
            ip: [0; 4],
            ipx: [0; 10],
            port: 0,
        }
    }
}

impl NetAdr {
    pub fn unused() -> NetAdr {
        NetAdr::default()
    }
    pub fn loopback() -> NetAdr {
        NetAdr {
            ty: NetAdrType::Loopback,
            ..Default::default()
        }
    }
    /// `port_host` — порт в host byte order (как аргумент htons в C).
    pub fn ip(ip: [u8; 4], port_host: u16) -> NetAdr {
        NetAdr {
            ty: NetAdrType::Ip,
            ip,
            ipx: [0; 10],
            port: port_host.to_be(),
        }
    }
    pub fn broadcast(port_host: u16) -> NetAdr {
        NetAdr {
            ty: NetAdrType::Broadcast,
            port: port_host.to_be(),
            ..Default::default()
        }
    }
    pub fn ipx(ipx: [u8; 10], port_host: u16) -> NetAdr {
        NetAdr {
            ty: NetAdrType::Ipx,
            ipx,
            port: port_host.to_be(),
            ..Default::default()
        }
    }
    pub fn broadcast_ipx(port_host: u16) -> NetAdr {
        NetAdr {
            ty: NetAdrType::BroadcastIpx,
            port: port_host.to_be(),
            ..Default::default()
        }
    }
    /// Порт в host byte order (C: `ntohs(a->port)`).
    pub fn port_host(&self) -> u16 {
        u16::from_be(self.port)
    }
    pub fn set_port_host(&mut self, p: u16) {
        self.port = p.to_be();
    }
    /// C: `NET_IsLocalAddress` — только NA_LOOPBACK.
    pub fn is_local_address(&self) -> bool {
        self.ty == NetAdrType::Loopback
    }
    /// C: `NET_SockadrToNetadr`: AF_INET заполняет адрес, прочие семейства
    /// оставляют `a` без изменений (в C вызывающий зануляет его заранее).
    pub fn sockadr_to_netadr(&mut self, s: &SocketAddr) {
        if let SocketAddr::V4(v4) = s {
            self.ty = NetAdrType::Ip;
            self.ip = v4.ip().octets();
            self.port = v4.port().to_be();
        }
    }
    pub fn from_socket_addr(s: &SocketAddr) -> Option<NetAdr> {
        match s {
            SocketAddr::V4(_) => {
                let mut a = NetAdr::default();
                a.sockadr_to_netadr(s);
                Some(a)
            }
            SocketAddr::V6(_) => None,
        }
    }
    /// C: `NET_NetadrToSockadr` для IP/BROADCAST. IPX сокета нет (стаб,
    /// как сборка без XASH_IPX) -> None.
    pub fn to_socket_addr(&self) -> Option<SocketAddr> {
        match self.ty {
            NetAdrType::Broadcast => {
                Some(SocketAddr::from((Ipv4Addr::new(255, 255, 255, 255), self.port_host())))
            }
            NetAdrType::Ip => Some(SocketAddr::from((
                Ipv4Addr::from(self.ip),
                self.port_host(),
            ))),
            _ => None,
        }
    }
    /// C: `NET_AdrToString`. Для NA_BROADCAST/NA_UNUSED в сборке без
    /// XASH_IPX возвращает NULL -> None.
    pub fn adr_to_string(&self) -> Option<String> {
        match self.ty {
            NetAdrType::Loopback => Some("loopback".to_string()),
            NetAdrType::Ip => Some(format!(
                "{}.{}.{}.{}:{}",
                self.ip[0], self.ip[1], self.ip[2], self.ip[3],
                self.port_host()
            )),
            NetAdrType::Ipx | NetAdrType::BroadcastIpx => Some(format!(
                "{:02x}{:02x}{:02x}{:02x}:{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}:{}",
                self.ipx[0], self.ipx[1], self.ipx[2], self.ipx[3], self.ipx[4], self.ipx[5],
                self.ipx[6], self.ipx[7], self.ipx[8], self.ipx[9],
                self.port_host()
            )),
            _ => None,
        }
    }
    /// C: `NET_BaseAdrToString` (без порта).
    pub fn base_adr_to_string(&self) -> Option<String> {
        match self.ty {
            NetAdrType::Loopback => Some("loopback".to_string()),
            NetAdrType::Ip => Some(format!(
                "{}.{}.{}.{}",
                self.ip[0], self.ip[1], self.ip[2], self.ip[3]
            )),
            NetAdrType::Ipx | NetAdrType::BroadcastIpx => Some(format!(
                "{:02x}{:02x}{:02x}{:02x}:{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
                self.ipx[0], self.ipx[1], self.ipx[2], self.ipx[3], self.ipx[4], self.ipx[5],
                self.ipx[6], self.ipx[7], self.ipx[8], self.ipx[9]
            )),
            _ => None,
        }
    }
    pub fn equal_adr(&self, b: &NetAdr) -> bool {
        net_compare_adr(self, b)
    }
    pub fn equal_base_adr(&self, b: &NetAdr) -> bool {
        net_compare_base_adr(self, b)
    }
}

/// C: `NET_CompareBaseAdr`. NA_BROADCAST/NA_UNUSED/NA_BROADCAST_IPX
/// попадают в "bad address type" -> false (квирк сохранён).
pub fn net_compare_base_adr(a: &NetAdr, b: &NetAdr) -> bool {
    if a.ty != b.ty {
        return false;
    }
    match a.ty {
        NetAdrType::Loopback => true,
        NetAdrType::Ip => a.ip == b.ip,
        NetAdrType::Ipx => a.ipx == b.ipx,
        _ => false,
    }
}

/// C: `NET_CompareAdr` (с портом, сырое сравнение поля port).
pub fn net_compare_adr(a: &NetAdr, b: &NetAdr) -> bool {
    if a.ty != b.ty {
        return false;
    }
    match a.ty {
        NetAdrType::Loopback => true,
        NetAdrType::Ip => a.ip == b.ip && a.port == b.port,
        NetAdrType::Ipx => a.ipx == b.ipx && a.port == b.port,
        _ => false,
    }
}

/// C: `NET_IsLocalAddress`.
pub fn net_is_local_address(adr: &NetAdr) -> bool {
    adr.is_local_address()
}

// ============================================================================
// Ошибки сокетов (NET_ErrorString / WSA-таблица)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetError {
    WouldBlock,
    ConnectionReset,
    AddrNotAvailable,
    NotConnected,
    Other(String),
}

impl NetError {
    pub fn from_io(e: &std::io::Error) -> NetError {
        use std::io::ErrorKind::*;
        match e.kind() {
            WouldBlock => NetError::WouldBlock,
            ConnectionReset => NetError::ConnectionReset,
            AddrNotAvailable => NetError::AddrNotAvailable,
            NotConnected => NetError::NotConnected,
            _ => {
                if e.raw_os_error() == Some(11) {
                    NetError::WouldBlock // EAGAIN на части платформ
                } else {
                    NetError::Other(e.to_string())
                }
            }
        }
    }
    /// C (POSIX): `strerror(errno)`.
    pub fn message(&self) -> String {
        match self {
            NetError::WouldBlock => "Resource temporarily unavailable".to_string(),
            NetError::ConnectionReset => "Connection reset by peer".to_string(),
            NetError::AddrNotAvailable => "Cannot assign requested address".to_string(),
            NetError::NotConnected => "Transport endpoint is not connected".to_string(),
            NetError::Other(s) => s.clone(),
        }
    }
}

/// C (Win32): `NET_ErrorString` — таблица WSA-кодов, включая опечатку
/// "WSWSAECONNABORTEDAEINTR" для WSAECONNABORTED (10053).
pub fn wsa_error_string(code: i32) -> &'static str {
    // Значения WSA* — канонические из winsock.h.
    match code {
        10004 => "WSAEINTR",
        10009 => "WSAEBADF",
        10013 => "WSAEACCES",
        10035 => "WSAEWOULDBLOCK",
        10036 => "WSAEINPROGRESS",
        10037 => "WSAEALREADY",
        10038 => "WSAENOTSOCK",
        10039 => "WSAEDESTADDRREQ",
        10040 => "WSAEMSGSIZE",
        10041 => "WSAEPROTOTYPE",
        10042 => "WSAENOPROTOOPT",
        10043 => "WSAEPROTONOSUPPORT",
        10044 => "WSAESOCKTNOSUPPORT",
        10045 => "WSAEOPNOTSUPP",
        10046 => "WSAEPFNOSUPPORT",
        10047 => "WSAEAFNOSUPPORT",
        10048 => "WSAEADDRINUSE",
        10049 => "WSAEADDRNOTAVAIL",
        10050 => "WSAENETDOWN",
        10051 => "WSAENETUNREACH",
        10052 => "WSAENETRESET",
        10053 => "WSWSAECONNABORTEDAEINTR", // опечатка оригинала
        10054 => "WSAECONNRESET",
        10055 => "WSAENOBUFS",
        10056 => "WSAEISCONN",
        10057 => "WSAENOTCONN",
        10058 => "WSAESHUTDOWN",
        10059 => "WSAETOOMANYREFS",
        10060 => "WSAETIMEDOUT",
        10061 => "WSAECONNREFUSED",
        10062 => "WSAELOOP",
        10063 => "WSAENAMETOOLONG",
        10064 => "WSAEHOSTDOWN",
        10065 => "WSAEHOSTUNREACH",
        10091 => "WSASYSNOTREADY",
        10092 => "WSAVERNOTSUPPORTED",
        10093 => "WSANOTINITIALISED",
        11001 => "WSAHOST_NOT_FOUND",
        11002 => "WSATRY_AGAIN",
        11003 => "WSANO_RECOVERY",
        11004 => "WSANO_DATA",
        10100 => "WSAEDISCON",
        10101 => "WSASYSNOTREADY",
        10102 => "WSAVERNOTSUPPORTED",
        10103 => "WSANOTINITIALISED",
        10109 => "WSAEPROTONOSUPPORT",
        _ => "NO ERROR",
    }
}

// ============================================================================
// Разбор адресов: NET_StringToSockaddr / NET_StringToAdr[_NB]
// ============================================================================

/// C atoi: пропуск ведущих пробелов, знак, цифры; хвост игнорируется.
pub fn c_atoi(s: &str) -> i32 {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && (bytes[i] as char).is_whitespace() {
        i += 1;
    }
    let mut neg = false;
    if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
        neg = bytes[i] == b'-';
        i += 1;
    }
    let mut val: i64 = 0;
    let mut any = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        val = val.saturating_mul(10).saturating_add((bytes[i] - b'0') as i64);
        any = true;
        i += 1;
    }
    if !any {
        return 0;
    }
    let v = if neg { -val } else { val };
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// Классический inet_aton/inet_addr: 1..4 частей, dec/oct(0x)/hex(0x),
/// последняя часть занимает оставшиеся байты. Ошибка -> INADDR_NONE.
pub fn parse_inet_addr(s: &str) -> [u8; 4] {
    const NONE: [u8; 4] = [255, 255, 255, 255];
    let parts: Vec<&str> = s.split('.').collect();
    if parts.is_empty() || parts.len() > 4 {
        return NONE;
    }
    let mut vals: Vec<u32> = Vec::with_capacity(parts.len());
    for p in &parts {
        match parse_inet_part(p) {
            Some(v) => vals.push(v),
            None => return NONE,
        }
    }
    let n = vals.len();
    // все части, кроме последней, — байты
    for &v in &vals[..n - 1] {
        if v > 255 {
            return NONE;
        }
    }
    let last_max: u32 = match n {
        1 => u32::MAX,
        2 => 0x00FF_FFFF,
        3 => 0x0000_FFFF,
        _ => 255,
    };
    if vals[n - 1] > last_max {
        return NONE;
    }
    let mut addr: u32 = 0;
    for &v in &vals[..n - 1] {
        addr = (addr << 8) | v;
    }
    // Префиксные части занимают старшие байты: после цикла в `addr`
    // (n-1) байт в младшей позиции, сдвигаем их наверх (при n==1
    // единственная часть — всё значение целиком).
    addr = if n == 1 {
        vals[0]
    } else {
        (addr << (8 * (5 - n))) | vals[n - 1]
    };
    addr.to_be_bytes()
}

fn parse_inet_part(p: &str) -> Option<u32> {
    if p.is_empty() {
        return None;
    }
    let (radix, digits) = if let Some(hex) = p.strip_prefix("0x").or_else(|| p.strip_prefix("0X")) {
        (16, hex)
    } else if p.len() > 1 && p.starts_with('0') {
        (8, p)
    } else {
        (10, p)
    };
    if digits.is_empty() {
        return None;
    }
    u32::from_str_radix(digits, radix).ok()
}

/// Проверка и разбор IPX-строки вида `XXXXXXXX:YYYYYYYYYYYY:PORT`
/// (C: len>=23, s[8]==':', s[21]==':', hex-пары, порт %u -> htons).
/// В C при битой hex-паре sscanf оставляет val неинициализированным;
/// здесь битой паре соответствует 0 (документированное отклонение).
pub fn parse_ipx_string(s: &str) -> Option<([u8; 10], u16)> {
    let b = s.as_bytes();
    if b.len() < 23 || b[8] != b':' || b[21] != b':' {
        return None;
    }
    let hex2 = |i: usize| -> u8 {
        let t = std::str::from_utf8(&b[i..i + 2]).unwrap_or("");
        u8::from_str_radix(t, 16).unwrap_or(0)
    };
    let mut ipx = [0u8; 10];
    ipx[0] = hex2(0);
    ipx[1] = hex2(2);
    ipx[2] = hex2(4);
    ipx[3] = hex2(6);
    ipx[4] = hex2(9);
    ipx[5] = hex2(11);
    ipx[6] = hex2(13);
    ipx[7] = hex2(15);
    ipx[8] = hex2(17);
    ipx[9] = hex2(19);
    // %u в C: пропуск пробелов, необязательный знак, десятичные цифры.
    let rest = &s[22..];
    let port_u32 = c_atoi(rest) as u32;
    // (word)val -> htons: host-значение порта до htons.
    Some((ipx, port_u32 as u16))
}

/// Разрезание ":port" как в C-цикле: хост — до первого ':', порт —
/// atoi после ПОСЛЕДНЕГО ':' (цикл не прерывается); порт обрезан
/// кастом (short)Q_atoi(...), т.е. host-значение `as u16` после i16.
fn split_host_port(s: &str) -> (String, u16) {
    match s.find(':') {
        None => (s.to_string(), 0),
        Some(first) => {
            let host = &s[..first];
            let after_last = match s.rfind(':') {
                Some(last) => &s[last + 1..],
                None => "",
            };
            let p = (c_atoi(after_last) as i16) as u16;
            (host.to_string(), p)
        }
    }
}

/// Разрешение имён: C — getaddrinfo(AF_INET) / gethostbyname.
/// None = не разрешилось (C возвращает 0 из NET_StringToSockaddr).
pub trait HostResolver {
    fn resolve_ipv4(&self, host: &str) -> Option<[u8; 4]>;
}

/// Реализация на std ToSocketAddrs (AF_INET фильтр; IPv6 отбрасывается).
pub struct StdResolver;

impl HostResolver for StdResolver {
    fn resolve_ipv4(&self, host: &str) -> Option<[u8; 4]> {
        let query = format!("{}:0", host);
        let iter = query.to_socket_addrs().ok()?;
        for a in iter {
            if let SocketAddr::V4(v4) = a {
                return Some(v4.ip().octets());
            }
        }
        None
    }
}

/// Состояние асинхронного потока разрешения (C: static nsthread).
/// Реального потока здесь нет: завершение симулируется вызовом
/// `complete()` — зеркалит поля busy/result/hostname C-структуры.
#[derive(Debug, Default, Clone)]
pub struct NsResolveCache {
    pub hostname: String,
    pub result: [u8; 4],
    pub busy: bool,
    /// Симуляция "create_thread failed" -> asyncfailed -> sync fallback.
    pub spawn_fails: bool,
}

impl NsResolveCache {
    pub fn new() -> NsResolveCache {
        NsResolveCache::default()
    }
    /// NET_ResolveThread: записать результат и сбросить busy.
    pub fn complete(&mut self, ip: [u8; 4]) {
        self.result = ip;
        self.busy = false;
    }
    pub fn complete_failed(&mut self) {
        self.result = [0; 4];
        self.busy = false;
    }
}

/// Итог `NET_StringToSockaddr`: C возвращает 1 / 0 / 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SockaddrResult {
    Ok,
    Failed,
    Pending,
}

impl SockaddrResult {
    pub fn code(self) -> i32 {
        match self {
            SockaddrResult::Failed => 0,
            SockaddrResult::Ok => 1,
            SockaddrResult::Pending => 2,
        }
    }
}

fn is_localhost_or_loopback(s: &str) -> bool {
    s.eq_ignore_ascii_case("localhost") || s.eq_ignore_ascii_case("loopback")
}

/// Ядро NET_StringToSockaddr без localhost-особой ветки (она — в
/// NET_StringToAdr). Заполняет `adr` только при Ok, как C заполняет sadr.
fn string_to_sockaddr_inner(
    s: &str,
    adr: &mut NetAdr,
    nonblocking: bool,
    resolver: &dyn HostResolver,
    cache: Option<&mut NsResolveCache>,
) -> SockaddrResult {
    if let Some((ipx, port_host)) = parse_ipx_string(s) {
        *adr = NetAdr::ipx(ipx, port_host);
        return SockaddrResult::Ok;
    }
    let (host, port_host) = split_host_port(s);
    let ip: [u8; 4];
    if host.as_bytes().first().map_or(false, u8::is_ascii_digit) {
        ip = parse_inet_addr(&host);
    } else if nonblocking {
        // CAN_ASYNC_NS_RESOLVE ветка.
        let cache = match cache {
            Some(c) => c,
            None => {
                // Нет кэша = async недоступен: sync fallback как в C
                // (asyncfailed -> pGetHostByName + `if (!ip) return 0;`).
                // Ветка расходится (return), поэтому тип arm — `!`,
                // а не `&mut NsResolveCache`.
                match resolver.resolve_ipv4(&host) {
                    Some(v) if v != [0; 4] => {
                        *adr = NetAdr::ip(v, port_host);
                        return SockaddrResult::Ok;
                    }
                    _ => return SockaddrResult::Failed,
                }
            }
        };
        if cache.busy {
            return SockaddrResult::Pending;
        }
        if cache.hostname == host {
            ip = cache.result;
            cache.hostname.clear();
            // detach_thread — no-op в этой модели.
            if ip == [0; 4] {
                return SockaddrResult::Failed;
            }
        } else {
            cache.hostname = host.clone();
            cache.busy = true;
            cache.result = [0; 4];
            if cache.spawn_fails {
                cache.busy = false;
                // asyncfailed -> синхронный fallback ниже.
                match resolver.resolve_ipv4(&host) {
                    Some(v) => {
                        ip = v;
                        *adr = NetAdr::ip(ip, port_host);
                        return SockaddrResult::Ok;
                    }
                    None => return SockaddrResult::Failed,
                }
            }
            return SockaddrResult::Pending;
        }
    } else {
        match resolver.resolve_ipv4(&host) {
            Some(v) => ip = v,
            None => return SockaddrResult::Failed,
        }
    }
    if ip == [0; 4] && !host
        .as_bytes()
        .first()
        .map_or(false, u8::is_ascii_digit)
    {
        // C: `if (!ip) return 0;` — но INADDR_NONE (255.255.255.255)
        // как u32 ненулевой и проходит; числовой путь сюда не доходит
        // с ip==0 через resolver, только hostname "0.0.0.0" дал бы 0.
        // Сохраняем C-правило для resolver-пути:
        return SockaddrResult::Failed;
    }
    *adr = NetAdr::ip(ip, port_host);
    SockaddrResult::Ok
}

/// C: `NET_StringToSockaddr(nonblocking=false)` -> bool+adr.
/// Возвращает None при провале (C: 0).
pub fn net_string_to_sockaddr(
    s: &str,
    resolver: &dyn HostResolver,
) -> Option<NetAdr> {
    let mut adr = NetAdr::default();
    match string_to_sockaddr_inner(s, &mut adr, false, resolver, None) {
        SockaddrResult::Ok => Some(adr),
        _ => None,
    }
}

/// C: `NET_StringToAdr` — out-параметр зануляется до разбора,
/// "localhost"/"loopback" (целиком, без порта) -> NA_LOOPBACK.
pub fn net_string_to_adr_out(s: &str, adr: &mut NetAdr, resolver: &dyn HostResolver) -> bool {
    *adr = NetAdr::default();
    if is_localhost_or_loopback(s) {
        adr.ty = NetAdrType::Loopback;
        return true;
    }
    match net_string_to_sockaddr(s, resolver) {
        Some(a) => {
            *adr = a;
            true
        }
        None => false,
    }
}

/// C: `NET_StringToAdr` — удобная обёртка.
pub fn net_string_to_adr(s: &str, resolver: &dyn HostResolver) -> Option<NetAdr> {
    let mut adr = NetAdr::default();
    if net_string_to_adr_out(s, &mut adr, resolver) {
        Some(adr)
    } else {
        None
    }
}

/// C: `NET_StringToAdrNB` — возвращает 1 (true) / 0 / 2 (pending).
/// C возвращает `true` (=1) для loopback и при res==1.
pub fn net_string_to_adr_nb_out(
    s: &str,
    adr: &mut NetAdr,
    resolver: &dyn HostResolver,
    cache: &mut NsResolveCache,
) -> i32 {
    *adr = NetAdr::default();
    if is_localhost_or_loopback(s) {
        adr.ty = NetAdrType::Loopback;
        return 1;
    }
    let mut tmp = NetAdr::default();
    let r = string_to_sockaddr_inner(s, &mut tmp, true, resolver, Some(cache));
    match r {
        SockaddrResult::Ok => {
            *adr = tmp;
            1
        }
        SockaddrResult::Failed => 0,
        SockaddrResult::Pending => 2,
    }
}

// ============================================================================
// Loopback-буферы
// ============================================================================

#[derive(Debug, Clone)]
pub struct LoopMsg {
    pub data: Vec<u8>,
}

impl LoopMsg {
    pub fn datalen(&self) -> usize {
        self.data.len()
    }
}

/// Один loopback-канал (C: `loopback_t` с кольцом MAX_LOOPBACK).
#[derive(Debug, Clone)]
pub struct Loopback {
    pub msgs: Vec<LoopMsg>,
    pub get: u64,
    pub send: u64,
}

impl Loopback {
    pub fn new() -> Loopback {
        Loopback {
            msgs: (0..MAX_LOOPBACK)
                .map(|_| LoopMsg { data: Vec::new() })
                .collect(),
            get: 0,
            send: 0,
        }
    }
    pub fn clear(&mut self) {
        self.get = 0;
        self.send = 0;
    }
    /// C: `NET_GetLoopPacket` — копирует в out, возвращает длину.
    /// Если буфер меньше сообщения, C переполнился бы; здесь копируется
    /// min(datalen, out.len()), а возвращается datalen (как *length в C).
    pub fn get_packet(&mut self, out: &mut [u8]) -> Option<(NetAdr, usize)> {
        if self.send.wrapping_sub(self.get) > MAX_LOOPBACK as u64 {
            self.get = self.send - MAX_LOOPBACK as u64;
        }
        if self.get >= self.send {
            return None;
        }
        let i = (self.get as usize) & MASK_LOOPBACK;
        self.get += 1;
        let msg = &self.msgs[i];
        let n = msg.data.len().min(out.len());
        out[..n].copy_from_slice(&msg.data[..n]);
        let from = NetAdr::loopback();
        Some((from, msg.data.len()))
    }
    /// C: `NET_SendLoopPacket` пишет в это кольцо (вызывающий передаёт
    /// противоположный канал). Длина > NET_MAX_PAYLOAD обрезается —
    /// в C это было бы переполнение статического буфера.
    pub fn send_packet(&mut self, data: &[u8]) {
        let i = (self.send as usize) & MASK_LOOPBACK;
        self.send += 1;
        let n = data.len().min(NET_MAX_PAYLOAD);
        self.msgs[i].data.clear();
        self.msgs[i].data.extend_from_slice(&data[..n]);
    }
    pub fn pending(&self) -> u64 {
        self.send.saturating_sub(self.get)
    }
}

/// Пара loopback-каналов [client, server] (C: `loopbacks[NS_COUNT]`).
#[derive(Debug, Clone)]
pub struct LoopbackPair {
    pub backs: [Loopback; 2],
}

impl LoopbackPair {
    pub fn new() -> LoopbackPair {
        LoopbackPair {
            backs: [Loopback::new(), Loopback::new()],
        }
    }
    /// C: `NET_ClearLoopback`.
    pub fn clear(&mut self) {
        self.backs[0].clear();
        self.backs[1].clear();
    }
    pub fn get_packet(
        &mut self,
        sock: NetSrc,
        out: &mut [u8],
    ) -> Option<(NetAdr, usize)> {
        self.backs[sock.index()].get_packet(out)
    }
    /// C: `NET_SendLoopPacket` пишет в `loopbacks[sock^1]`.
    pub fn send_packet(&mut self, sock: NetSrc, data: &[u8]) {
        self.backs[sock.other().index()].send_packet(data);
    }
}

// ============================================================================
// Сокеты: трейт-обёртка над BSD/Winsock и std-адаптер
// ============================================================================

/// Локальный аналог C-обёрток socket/recvfrom/sendto/getsockname
/// на неблокирующем UDP-сокете (NET_IPSocket ставит FIONBIO и
/// SO_BROADCAST; std-адаптер делает то же при bind).
pub trait UdpSocket {
    fn recv_from(&mut self, buf: &mut [u8]) -> Result<(usize, NetAdr), NetError>;
    fn send_to(&mut self, data: &[u8], to: &NetAdr) -> Result<usize, NetError>;
    /// C: getsockname — локальный адрес сокета (для NET_GetLocalAddress).
    fn local_addr(&self) -> Option<NetAdr>;
    fn is_open(&self) -> bool {
        true
    }
}

/// Фабрика UDP-сокетов (C: `NET_IPSocket`) — отделена, чтобы
/// NET_OpenIP/NET_Config можно было тестировать на моках.
pub trait UdpFactory {
    fn bind_udp(&mut self, interface: &str, port: i32) -> Option<Box<dyn UdpSocket>>;
}

/// Реальный адаптер поверх `std::net::UdpSocket`:
/// nonblocking=true (FIONBIO), broadcast=true (SO_BROADCAST).
pub struct StdUdpSocketAdapter {
    inner: StdUdpSocket,
}

impl StdUdpSocketAdapter {
    pub fn new(inner: StdUdpSocket) -> StdUdpSocketAdapter {
        StdUdpSocketAdapter { inner }
    }
    pub fn inner(&self) -> &StdUdpSocket {
        &self.inner
    }
}

impl UdpSocket for StdUdpSocketAdapter {
    fn recv_from(&mut self, buf: &mut [u8]) -> Result<(usize, NetAdr), NetError> {
        let (n, addr) = self
            .inner
            .recv_from(buf)
            .map_err(|e| NetError::from_io(&e))?;
        let from = NetAdr::from_socket_addr(&addr).unwrap_or_default();
        Ok((n, from))
    }
    fn send_to(&mut self, data: &[u8], to: &NetAdr) -> Result<usize, NetError> {
        let sa = to
            .to_socket_addr()
            .ok_or_else(|| NetError::Other("unsupported address type (IPX stub)".to_string()))?;
        self.inner
            .send_to(data, sa)
            .map_err(|e| NetError::from_io(&e))
    }
    fn local_addr(&self) -> Option<NetAdr> {
        self.inner
            .local_addr()
            .ok()
            .and_then(|a| NetAdr::from_socket_addr(&a))
    }
}

/// C: `NET_IPSocket(interface, port)` на std: пустой интерфейс или
/// "localhost" -> INADDR_ANY; PORT_ANY -> порт 0; порт из строки
/// интерфейса затирается аргументом port (как в C).
pub fn bind_std_udp(
    interface: &str,
    port: i32,
    resolver: &dyn HostResolver,
) -> Option<StdUdpSocketAdapter> {
    let addr: SocketAddr = if interface.is_empty() || interface.eq_ignore_ascii_case("localhost") {
        SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0))
    } else {
        let mut a = NetAdr::default();
        // C вызывает NET_StringToSockaddr(interface) и игнорирует результат;
        // при провале остаётся занулённый sockaddr_in (0.0.0.0).
        string_to_sockaddr_inner(interface, &mut a, false, resolver, None);
        a.to_socket_addr()?
    };
    let port_host: u16 = if port == PORT_ANY {
        0
    } else {
        port as u16
    };
    let bind_addr = SocketAddr::from((match addr {
        SocketAddr::V4(v4) => *v4.ip(),
        SocketAddr::V6(_) => Ipv4Addr::UNSPECIFIED,
    }, port_host));
    let sock = StdUdpSocket::bind(bind_addr).ok()?;
    let _ = sock.set_nonblocking(true);
    let _ = sock.set_broadcast(true); // C-POSIX при ошибке только ворнит
    Some(StdUdpSocketAdapter::new(sock))
}

/// Фабрика на std — используется настоящим NetSystem.
pub struct StdUdpFactory {
    pub resolver: StdResolver,
}

impl Default for StdUdpFactory {
    fn default() -> Self {
        StdUdpFactory {
            resolver: StdResolver,
        }
    }
}

impl UdpFactory for StdUdpFactory {
    fn bind_udp(&mut self, interface: &str, port: i32) -> Option<Box<dyn UdpSocket>> {
        bind_std_udp(interface, port, &self.resolver)
            .map(|s| Box::new(s) as Box<dyn UdpSocket>)
    }
}

/// Скриптовый мок UDP-сокета для тестов диспетчеризации.
pub struct MockUdpSocket {
    pub inbound: VecDeque<(NetAdr, Vec<u8>)>,
    pub sent: Vec<(NetAdr, Vec<u8>)>,
    pub local: NetAdr,
    pub fail_send: Option<NetError>,
    pub fail_recv: Option<NetError>,
    open: bool,
}

impl MockUdpSocket {
    pub fn new(local: NetAdr) -> MockUdpSocket {
        MockUdpSocket {
            inbound: VecDeque::new(),
            sent: Vec::new(),
            local,
            fail_send: None,
            fail_recv: None,
            open: true,
        }
    }
    pub fn queue_incoming(&mut self, from: NetAdr, data: &[u8]) {
        self.inbound.push_back((from, data.to_vec()));
    }
    pub fn close(&mut self) {
        self.open = false;
    }
}

impl UdpSocket for MockUdpSocket {
    fn recv_from(&mut self, buf: &mut [u8]) -> Result<(usize, NetAdr), NetError> {
        if let Some(e) = &self.fail_recv {
            return Err(e.clone());
        }
        match self.inbound.pop_front() {
            None => Err(NetError::WouldBlock),
            Some((from, data)) => {
                let n = data.len().min(buf.len());
                buf[..n].copy_from_slice(&data[..n]);
                Ok((data.len(), from))
            }
        }
    }
    fn send_to(&mut self, data: &[u8], to: &NetAdr) -> Result<usize, NetError> {
        if let Some(e) = &self.fail_send {
            return Err(e.clone());
        }
        self.sent.push((*to, data.to_vec()));
        Ok(data.len())
    }
    fn local_addr(&self) -> Option<NetAdr> {
        if self.open {
            Some(self.local)
        } else {
            None
        }
    }
    fn is_open(&self) -> bool {
        self.open
    }
}

// ============================================================================
// Движковые зависимости
// ============================================================================

/// Зависимости network.c от остального движка (cvar'ы, host.*, Msg).
/// Реализации вне этого крейта — у оркестратора; здесь только контракт.
pub trait EngineNet {
    fn is_dedicated(&self) -> bool;
    fn sv_active(&self) -> bool;
    fn cl_active(&self) -> bool;
    fn var_int(&self, name: &str) -> i32;
    fn var_string(&self, name: &str) -> String;
    fn var_float(&self, name: &str) -> f32 {
        self.var_int(name) as f32
    }
    fn var_modified(&self, name: &str) -> bool;
    fn clear_var_modified(&mut self, name: &str);
    fn set_var_float(&mut self, name: &str, v: f32);
    fn hostname(&self) -> String;
    /// host.realtime (секунды, монотонные для движка — double в C).
    fn realtime(&self) -> f64;
    fn developer(&self) -> i32 {
        self.var_int("developer")
    }
    fn random_long(&self, _min: i32, _max: i32) -> i32 {
        0
    }
    fn msg(&mut self, s: &str);
    /// C Host_Error не возвращается (longjmp). Здесь — строка ошибки,
    /// вызывающий обязан остановиться (NET_Config возвращает Err).
    fn host_error(&mut self, s: &str) -> String {
        s.to_string()
    }
}

fn bound_f32(min: f32, v: f32, max: f32) -> f32 {
    // C: bound(0.0, dt, 0.1)
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

// ============================================================================
// Fakelag / fakeloss (NET_LagPacket)
// ============================================================================

#[derive(Debug, Clone)]
pub struct PacketLag {
    pub data: Vec<u8>,
    pub from: NetAdr,
    pub receivedtime: f32,
}

/// Очередь задержанных пакетов одного канала
/// (C: двусвязный список packetlag_t с sentinel-головой lagdata[sock]).
pub type LagQueue = VecDeque<PacketLag>;

/// Доставленный (или входящий) пакет для NET_GetPacket-обёрток.
#[derive(Debug, Clone)]
pub struct Packet {
    pub from: NetAdr,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct LagSimulator {
    pub queues: [LagQueue; 2],
    /// static float fakelag в C (миллисекунды).
    pub fakelag: f32,
    /// static double lasttime в NET_AdjustLag.
    lasttime: f64,
    /// static int losscount[2] в NET_LagPacket.
    losscount: [i32; 2],
}

impl Default for LagSimulator {
    fn default() -> Self {
        LagSimulator::new()
    }
}

impl LagSimulator {
    pub fn new() -> LagSimulator {
        LagSimulator {
            queues: [VecDeque::new(), VecDeque::new()],
            fakelag: 0.0,
            lasttime: 0.0,
            losscount: [0, 0],
        }
    }
    /// C: `NET_ClearLaggedList`.
    pub fn clear_list(sock: NetSrc, q: &mut LagQueue) {
        let _ = sock;
        q.clear();
    }
    /// C: `NET_ClearLagData(bClient, bServer)`.
    pub fn clear_lag_data(&mut self, b_client: bool, b_server: bool) {
        if b_client {
            self.queues[NetSrc::Client.index()].clear();
        }
        if b_server {
            self.queues[NetSrc::Server.index()].clear();
        }
    }
    /// C: `NET_AddToLagged` — append в хвост, receivedtime = timestamp.
    pub fn add_to_lagged(
        &mut self,
        sock: NetSrc,
        from: &NetAdr,
        data: &[u8],
        timestamp: f32,
    ) {
        let n = data.len().min(NET_MAX_PAYLOAD);
        self.queues[sock.index()].push_back(PacketLag {
            data: data[..n].to_vec(),
            from: *from,
            receivedtime: timestamp,
        });
    }
    /// C: `NET_AdjustLag`. Возвращает true, если сработал forced-zero
    /// (C в этом случае печатает предупреждение и Cvar_SetFloat("fakelag",0)).
    pub fn adjust_lag(&mut self, eng: &mut dyn EngineNet) -> bool {
        let now = eng.realtime();
        let dt = bound_f32(0.0, (now - self.lasttime) as f32, 0.1) as f64;
        self.lasttime = now;
        let target = eng.var_float("fakelag");
        if eng.developer() >= D_ERROR || target == 0.0 {
            if target != self.fakelag {
                let diff = target - self.fakelag;
                let mut converge = (dt * 200.0) as f32;
                if diff.abs() < converge {
                    converge = diff.abs();
                }
                if diff < 0.0 {
                    converge = -converge;
                }
                self.fakelag += converge;
            }
            false
        } else {
            eng.msg("Server must enable dev-mode to activate fakelag\n");
            eng.set_var_float("fakelag", 0.0);
            self.fakelag = 0.0;
            true
        }
    }
    /// C: `NET_LagPacket`.
    ///
    /// newdata=true: пакет сначала проходит fakeloss (может быть потерян
    /// -> None), затем встаёт в очередь; после этого ищется первый
    /// созревшее по времени пакет (включая свежепоставленный, если
    /// fakelag мал) и возвращается он.
    /// fakelag<=0: очереди очищаются, возвращается сам пакет (newdata)
    /// или None (false в C).
    pub fn lag_packet(
        &mut self,
        eng: &mut dyn EngineNet,
        newdata: bool,
        sock: NetSrc,
        from: &NetAdr,
        data: &[u8],
    ) -> Option<Packet> {
        if self.fakelag <= 0.0 {
            self.clear_lag_data(true, true);
            if newdata {
                return Some(Packet {
                    from: *from,
                    data: data.to_vec(),
                });
            }
            return None;
        }
        let curtime = eng.realtime() as f32;
        if newdata {
            let fakeloss = eng.var_float("fakeloss");
            if fakeloss != 0.0 {
                if eng.developer() >= D_ERROR {
                    let idx = sock.index();
                    self.losscount[idx] += 1;
                    if fakeloss <= 0.0 {
                        // отрицательное значение: терять каждый n-й
                        let mut ninterval = fakeloss.abs() as i32;
                        if ninterval < 2 {
                            ninterval = 2;
                        }
                        if self.losscount[idx] % ninterval == 0 {
                            return None;
                        }
                    } else if (eng.random_long(0, 100) as f32) <= fakeloss {
                        return None;
                    }
                } else {
                    eng.set_var_float("fakeloss", 0.0);
                }
            }
            self.add_to_lagged(sock, from, data, curtime);
        }
        let deadline = curtime - (self.fakelag / 1000.0);
        let q = &mut self.queues[sock.index()];
        let pos = q.iter().position(|p| p.receivedtime <= deadline);
        match pos {
            Some(i) => {
                let p = q.remove(i).expect("position checked");
                Some(Packet {
                    from: p.from,
                    data: p.data,
                })
            }
            None => None,
        }
    }
    pub fn queued(&self, sock: NetSrc) -> usize {
        self.queues[sock.index()].len()
    }
}

// ============================================================================
// Маршрутизация пакетов (чистая логика NET_SendPacket/NET_GetPacket)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendRoute {
    Loopback,
    Ip,
    Ipx,
    BadType,
}

/// C: выбор сокета в NET_SendPacket по to.type.
pub fn send_route(ty: NetAdrType) -> SendRoute {
    match ty {
        NetAdrType::Loopback => SendRoute::Loopback,
        NetAdrType::Broadcast | NetAdrType::Ip => SendRoute::Ip,
        NetAdrType::Ipx | NetAdrType::BroadcastIpx => SendRoute::Ipx,
        NetAdrType::Unused => SendRoute::BadType,
    }
}

/// C: `net_showpackets && *(int*)data == -1` — OOB-маркер (-1 = 0xFFFFFFFF).
pub fn is_oob_packet(data: &[u8]) -> bool {
    data.len() >= 4 && data[0] == 0xFF && data[1] == 0xFF && data[2] == 0xFF && data[3] == 0xFF
}

// ============================================================================
// NetSystem: NET_Init/Shutdown/Config/OpenIP/GetLocalAddress/GetPacket/SendPacket
// ============================================================================

pub struct NetSystem {
    pub loopbacks: LoopbackPair,
    pub lag: LagSimulator,
    ip_sockets: [Option<Box<dyn UdpSocket>>; 2],
    /// IPX-сокеты: стаб как сборка без XASH_IPX — всегда None
    /// (NET_IPXSocket/NET_OpenIPX скомпилированы вне).
    ipx_sockets: [Option<Box<dyn UdpSocket>>; 2],
    pub noip: bool,
    pub noipx: bool,
    winsock_initialized: bool,
    old_config: bool,
    config_first: bool,
    /// C: net_local.
    pub local: NetAdr,
    pub resolver_cache: NsResolveCache,
}

impl Default for NetSystem {
    fn default() -> Self {
        NetSystem::new(false, false)
    }
}

impl NetSystem {
    pub fn new(noip: bool, noipx: bool) -> NetSystem {
        NetSystem {
            loopbacks: LoopbackPair::new(),
            lag: LagSimulator::new(),
            ip_sockets: [None, None],
            ipx_sockets: [None, None],
            noip,
            noipx,
            winsock_initialized: false,
            old_config: false,
            config_first: true,
            local: NetAdr::default(),
            resolver_cache: NsResolveCache::new(),
        }
    }

    pub fn initialized(&self) -> bool {
        self.winsock_initialized
    }
    pub fn has_ip_socket(&self, sock: NetSrc) -> bool {
        self.ip_sockets[sock.index()].is_some()
    }
    pub fn set_ip_socket(
        &mut self,
        sock: NetSrc,
        s: Option<Box<dyn UdpSocket>>,
    ) {
        self.ip_sockets[sock.index()] = s;
    }
    pub fn ip_socket_local(&self, sock: NetSrc) -> Option<NetAdr> {
        self.ip_sockets[sock.index()]
            .as_ref()
            .and_then(|s| s.local_addr())
    }

    /// C: `NET_Init` (без cvar/command регистрации — это делает движок;
    /// Winsock-загрузка на std не требуется).
    pub fn init(&mut self) {
        self.winsock_initialized = true;
    }

    /// C: `NET_Shutdown`.
    pub fn shutdown(&mut self, eng: &mut dyn EngineNet, factory: &mut dyn UdpFactory) {
        if !self.winsock_initialized {
            return;
        }
        self.lag.clear_lag_data(true, true);
        let _ = self.config(false, false, eng, factory);
        self.winsock_initialized = false;
    }

    /// C: `NET_Restart_f`.
    pub fn restart(&mut self, eng: &mut dyn EngineNet, factory: &mut dyn UdpFactory) {
        self.shutdown(eng, factory);
        self.init();
    }

    /// C: `NET_ClearLoopback` вызывается в конце NET_Config.
    pub fn clear_loopback(&mut self) {
        self.loopbacks.clear();
    }

    /// C: `NET_OpenIP(changeport)`.
    pub fn open_ip(
        &mut self,
        changeport: bool,
        eng: &mut dyn EngineNet,
        factory: &mut dyn UdpFactory,
    ) -> Result<(), String> {
        let sv_nat = eng.var_int("sv_nat") != 0;
        let cl_nat = eng.var_int("cl_nat") != 0;
        let net_ip = eng.var_string("ip");

        if changeport && (eng.var_modified("port") || sv_nat) {
            self.ip_sockets[NetSrc::Server.index()] = None;
            eng.clear_var_modified("port");
        }
        if self.ip_sockets[NetSrc::Server.index()].is_none() {
            let mut port = eng.var_int("ip_hostport");
            if port == 0 {
                port = if sv_nat { PORT_ANY } else { eng.var_int("port") };
            }
            let s = factory.bind_udp(&net_ip, port);
            if s.is_none() && eng.is_dedicated() {
                let e = eng.host_error(
                    "Couldn't allocate dedicated server IP port.\nMaybe you're trying to run dedicated server twice?\n",
                );
                return Err(e);
            }
            self.ip_sockets[NetSrc::Server.index()] = s;
        }
        if eng.is_dedicated() {
            return Ok(());
        }
        if changeport && (eng.var_modified("clientport") || cl_nat) {
            self.ip_sockets[NetSrc::Client.index()] = None;
            eng.clear_var_modified("clientport");
        }
        if self.ip_sockets[NetSrc::Client.index()].is_none() {
            let mut port = eng.var_int("ip_clientport");
            if port == 0 {
                port = if cl_nat {
                    PORT_ANY
                } else {
                    eng.var_int("clientport")
                };
            }
            let mut s = factory.bind_udp(&net_ip, port);
            if s.is_none() {
                s = factory.bind_udp(&net_ip, PORT_ANY);
            }
            self.ip_sockets[NetSrc::Client.index()] = s;
        }
        Ok(())
    }

    /// C: `NET_GetLocalAddress`.
    pub fn get_local_address(
        &mut self,
        eng: &mut dyn EngineNet,
        resolver: &dyn HostResolver,
    ) {
        self.local = NetAdr::default();
        if self.noip {
            eng.msg("TCP/IP Disabled.\n");
            return;
        }
        let net_ip = eng.var_string("ip");
        let buff = if net_ip != "localhost" {
            net_ip
        } else {
            eng.hostname()
        };
        let buff511: String = buff.chars().take(511).collect();
        // C игнорирует возврат NET_StringToAdr.
        let mut adr = NetAdr::default();
        net_string_to_adr_out(&buff511, &mut adr, resolver);
        self.local = adr;
        match self.ip_socket_local(NetSrc::Server) {
            Some(sa) => {
                self.local.port = sa.port;
                let s = self
                    .local
                    .adr_to_string()
                    .unwrap_or_else(|| "loopback".to_string());
                eng.msg(&format!("Server IP address: {}\n", s));
            }
            None => {
                eng.msg("Could not get TCP/IP address, TCP/IP disabled\n");
                self.noip = true;
            }
        }
    }

    /// C: `NET_Config(multiplayer, changeport)`.
    /// Err — аналог Host_Error в NET_OpenIP на dedicated.
    pub fn config(
        &mut self,
        multiplayer: bool,
        changeport: bool,
        eng: &mut dyn EngineNet,
        factory: &mut dyn UdpFactory,
    ) -> Result<(), String> {
        if self.old_config == multiplayer
            && !eng.is_dedicated()
            && (eng.sv_active() || eng.cl_active())
        {
            return Ok(());
        }
        self.old_config = multiplayer;
        if !multiplayer && !eng.is_dedicated() {
            for i in 0..2 {
                self.ip_sockets[i] = None;
                self.ipx_sockets[i] = None;
            }
        } else {
            if !self.noip {
                self.open_ip(changeport, eng, factory)?;
            }
            // XASH_IPX: NET_OpenIPX — стаб (сокетов нет), как без XASH_IPX.
            if self.config_first {
                self.config_first = false;
                let r: &dyn HostResolver = &StdResolver;
                self.get_local_address(eng, r);
            }
        }
        self.clear_loopback();
        Ok(())
    }

    /// C: `NET_GetPacket(sock, from, data, length)`:
    /// возвращает Some((from, length)) и пишет пакет в buf, или None.
    pub fn get_packet(
        &mut self,
        sock: NetSrc,
        eng: &mut dyn EngineNet,
        buf: &mut [u8],
    ) -> Option<(NetAdr, usize)> {
        self.lag.adjust_lag(eng);

        // Loopback-путь: NET_LagPacket вызывается, результат игнорируется
        // (комментарий-квирк в шапке файла): если lag доставил созревшее
        // сообщение, оно перезаписывает буфер/from — как в C.
        let loop_res = self.loopbacks.get_packet(sock, buf);
        if let Some((from, len)) = loop_res {
            let incoming: Vec<u8> = buf[..len.min(buf.len())].to_vec();
            if let Some(p) = self.lag.lag_packet(eng, true, sock, &from, &incoming) {
                let n = p.data.len().min(buf.len());
                buf[..n].copy_from_slice(&p.data[..n]);
                return Some((p.from, p.data.len()));
            }
            return Some((from, len));
        }

        // Протоколы: 0 = IP, 1 = IPX (стаб — сокета нет, continue).
        let mut last_was_error = true; // C: ret = SOCKET_ERROR изначально
        let mut scratch = vec![0u8; NET_MAX_PAYLOAD];
        for protocol in 0..2 {
            let exists = if protocol == 0 {
                self.ip_sockets[sock.index()].is_some()
            } else {
                self.ipx_sockets[sock.index()].is_some()
            };
            if !exists {
                continue;
            }
            let sock_ref: &mut dyn UdpSocket = if protocol == 0 {
                self.ip_sockets[sock.index()].as_mut().unwrap().as_mut()
            } else {
                self.ipx_sockets[sock.index()].as_mut().unwrap().as_mut()
            };
            match sock_ref.recv_from(&mut scratch) {
                Err(NetError::WouldBlock) | Err(NetError::ConnectionReset) => {
                    // C: WSAEWOULDBLOCK/WSAECONNRESET (EWOULDBLOCK/ECONNRESET)
                    // молча возвращают false сразу, без следующего протокола.
                    return None;
                }
                Err(e) => {
                    eng.msg(&format!(
                        "NET_GetPacket: {} from {}\n",
                        e.message(),
                        NetAdr::default()
                            .adr_to_string()
                            .unwrap_or_default()
                    ));
                    last_was_error = true;
                    continue;
                }
                Ok((n, from)) => {
                    last_was_error = false;
                    if n == NET_MAX_PAYLOAD {
                        let fs = from.to_string_short();
                        eng.msg(&format!("NET_GetPacket: oversize packet from {}\n", fs));
                        continue;
                    }
                    let cp = n.min(buf.len());
                    buf[..cp].copy_from_slice(&scratch[..cp]);
                    return Some((from, n));
                }
            }
        }
        if last_was_error {
            // C: return NET_LagPacket(false, ...)
            let from = NetAdr::default();
            if let Some(p) = self.lag.lag_packet(eng, false, sock, &from, &[]) {
                let cp = p.data.len().min(buf.len());
                buf[..cp].copy_from_slice(&p.data[..cp]);
                return Some((p.from, p.data.len()));
            }
        }
        None
    }

    /// Удобная обёртка: пакет целиком в Vec (C-буфер NET_MAX_PAYLOAD).
    pub fn recv_packet(&mut self, sock: NetSrc, eng: &mut dyn EngineNet) -> Option<Packet> {
        let mut buf = vec![0u8; NET_MAX_PAYLOAD];
        let (from, len) = self.get_packet(sock, eng, &mut buf)?;
        buf.truncate(len.min(buf.len()));
        Some(Packet { from, data: buf })
    }

    /// C: `NET_SendPacket(sock, length, data, to)`.
    pub fn send_packet(
        &mut self,
        sock: NetSrc,
        eng: &mut dyn EngineNet,
        data: &[u8],
        to: &NetAdr,
    ) {
        if eng.var_int("net_showpackets") != 0 && is_oob_packet(data) {
            eng.msg(&format!("send packet {:4}\n", data.len()));
        }
        match send_route(to.ty) {
            SendRoute::Loopback => {
                self.loopbacks.send_packet(sock, data);
                return;
            }
            SendRoute::Ip => {
                if self.ip_sockets[sock.index()].is_none() {
                    return;
                }
            }
            SendRoute::Ipx => {
                // XASH_IPX стаб: сокета никогда нет -> молчаливый return.
                if self.ipx_sockets[sock.index()].is_none() {
                    return;
                }
            }
            SendRoute::BadType => {
                let shown: String = data[..data.len().min(256)]
                    .iter()
                    .take_while(|&&b| b != 0)
                    .map(|&b| b as char)
                    .collect();
                eng.msg(&format!(
                    "NET_SendPacket ( {}, {}, \"{}\", {} ): bad address type {}\n",
                    sock.index(),
                    data.len(),
                    shown,
                    to.ty as i32,
                    to.ty as i32
                ));
                return;
            }
        }
        let is_ipx = matches!(to.ty, NetAdrType::Ipx | NetAdrType::BroadcastIpx);
        let sock_ref: &mut dyn UdpSocket = if is_ipx {
            self.ipx_sockets[sock.index()].as_mut().unwrap().as_mut()
        } else {
            self.ip_sockets[sock.index()].as_mut().unwrap().as_mut()
        };
        match sock_ref.send_to(data, to) {
            Ok(_) => {}
            Err(NetError::WouldBlock) => return, // молча, как WSAEWOULDBLOCK
            Err(NetError::AddrNotAvailable)
                if matches!(to.ty, NetAdrType::Broadcast | NetAdrType::BroadcastIpx) =>
            {
                return; // PPP-линки не разрешают broadcast — молча
            }
            Err(e) => {
                eng.msg(&format!(
                    "NET_SendPacket: {} to {}\n",
                    e.message(),
                    to.adr_to_string().unwrap_or_default()
                ));
            }
        }
    }

    /// C: `NET_ClearLagData`.
    pub fn clear_lag_data(&mut self, b_client: bool, b_server: bool) {
        self.lag.clear_lag_data(b_client, b_server);
    }
}

impl NetAdr {
    fn to_string_short(&self) -> String {
        self.adr_to_string()
            .unwrap_or_else(|| format!("{:?}", self.ty))
    }
}

/// C: `NET_ShowIP_f` — строки "HostName: ...\nIP: ...\n..." или "Can't get host\n".
pub fn format_show_ip(host: Option<(String, Vec<[u8; 4]>)>) -> String {
    match host {
        None => "Can't get host\n".to_string(),
        Some((name, ips)) => {
            let mut s = format!("HostName: {}\n", name);
            for ip in &ips {
                s.push_str(&format!("IP: {}.{}.{}.{}\n", ip[0], ip[1], ip[2], ip[3]));
            }
            s
        }
    }
}

// ============================================================================
// HTTP-загрузчик (вторая половина network.c)
// ============================================================================

#[derive(Debug, Clone)]
pub struct HttpServer {
    pub host: String,
    pub port: i32,
    pub path: String,
    pub needfree: bool,
}

/// C: состояния enum connectionstate (HTTP_FreeFile сравнивает > HTTP_FREE).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(i32)]
pub enum ConnState {
    Free = 0,
    Opened = 1,
    Socket = 2,
    NsResolved = 3,
    Connected = 4,
    Request = 5,
    RequestSent = 6,
    ResponseReceived = 7,
}

impl ConnState {
    pub fn code(self) -> i32 {
        self as i32
    }
}

/// TCP-транспорт HTTP (C: socket/connect/send/recv на неблокирующем TCP).
pub enum ConnectError {
    InProgress,
    Failed(NetError),
}

pub trait TcpLike {
    fn connect(&mut self, to: &NetAdr) -> Result<(), ConnectError>;
    fn send(&mut self, data: &[u8]) -> Result<usize, NetError>;
    fn recv(&mut self, buf: &mut [u8]) -> Result<usize, NetError>;
    fn close(&mut self) {}
}

pub trait TcpFactory {
    fn create(&mut self) -> Box<dyn TcpLike>;
}

/// std-адаптер TCP. Внимание: TcpStream::connect в std блокирующий —
/// InProgress из него не получить (см. NEEDS в SUMMARY.md).
pub struct StdTcpLike {
    stream: Option<TcpStream>,
}

impl TcpLike for StdTcpLike {
    fn connect(&mut self, to: &NetAdr) -> Result<(), ConnectError> {
        let sa = to
            .to_socket_addr()
            .ok_or_else(|| ConnectError::Failed(NetError::Other("bad address".into())))?;
        match TcpStream::connect(sa) {
            Ok(s) => {
                let _ = s.set_nonblocking(true);
                self.stream = Some(s);
                Ok(())
            }
            Err(e) => Err(ConnectError::Failed(NetError::from_io(&e))),
        }
    }
    fn send(&mut self, data: &[u8]) -> Result<usize, NetError> {
        match &mut self.stream {
            Some(s) => {
                use std::io::Write as _;
                // TcpStream как Write; ошибка kind маппится как UDP.
                s.write(data).map_err(|e| NetError::from_io(&e))
            }
            None => Err(NetError::NotConnected),
        }
    }
    fn recv(&mut self, buf: &mut [u8]) -> Result<usize, NetError> {
        match &mut self.stream {
            Some(s) => {
                use std::io::Read as _;
                s.read(buf).map_err(|e| NetError::from_io(&e))
            }
            None => Err(NetError::NotConnected),
        }
    }
    fn close(&mut self) {
        self.stream = None;
    }
}

pub struct StdTcpFactory;

impl TcpFactory for StdTcpFactory {
    fn create(&mut self) -> Box<dyn TcpLike> {
        Box::new(StdTcpLike { stream: None })
    }
}

/// Скриптовый мок TCP для тестов HTTP_Run.
pub struct MockTcp {
    pub recv_chunks: VecDeque<Result<Vec<u8>, NetError>>,
    pub sent: Vec<u8>,
    pub connect_outcome: Result<(), ConnectError>,
    pub closed: bool,
    pub connected_to: Option<NetAdr>,
}

impl MockTcp {
    pub fn new() -> MockTcp {
        MockTcp {
            recv_chunks: VecDeque::new(),
            sent: Vec::new(),
            connect_outcome: Ok(()),
            closed: false,
            connected_to: None,
        }
    }
    pub fn queue_recv(&mut self, data: &[u8]) {
        self.recv_chunks.push_back(Ok(data.to_vec()));
    }
    pub fn queue_wouldblock(&mut self) {
        self.recv_chunks.push_back(Err(NetError::WouldBlock));
    }
}

impl Default for MockTcp {
    fn default() -> Self {
        MockTcp::new()
    }
}

impl TcpLike for MockTcp {
    fn connect(&mut self, to: &NetAdr) -> Result<(), ConnectError> {
        self.connected_to = Some(*to);
        match &self.connect_outcome {
            Ok(()) => Ok(()),
            Err(ConnectError::InProgress) => Err(ConnectError::InProgress),
            Err(ConnectError::Failed(e)) => Err(ConnectError::Failed(e.clone())),
        }
    }
    fn send(&mut self, data: &[u8]) -> Result<usize, NetError> {
        self.sent.extend_from_slice(data);
        Ok(data.len())
    }
    fn recv(&mut self, buf: &mut [u8]) -> Result<usize, NetError> {
        match self.recv_chunks.pop_front() {
            None => Err(NetError::WouldBlock),
            Some(Err(e)) => Err(e),
            Some(Ok(chunk)) => {
                let n = chunk.len().min(buf.len());
                buf[..n].copy_from_slice(&chunk[..n]);
                if chunk.len() > n {
                    self.recv_chunks
                        .push_front(Ok(chunk[n..].to_vec()));
                }
                Ok(n)
            }
        }
    }
    fn close(&mut self) {
        self.closed = true;
    }
}

/// Фабрика мока: каждый create() отдаёт новый MockTcp из очереди шаблонов
/// сложнее делить одно состояние — тесты используют один MockTcp через
/// Rc-обёртку ниже проще: MockTcp сам по себе как TcpFactory-источник
/// не нужен; см. тесты (factory из Vec<MockTcp>).
impl TcpFactory for Vec<MockTcp> {
    fn create(&mut self) -> Box<dyn TcpLike> {
        if self.is_empty() {
            Box::new(MockTcp::new())
        } else {
            Box::new(self.remove(0))
        }
    }
}

/// Файловый sink для закачки (C: FS_Open "wb" + FS_Write).
/// Реализацией может быть std::fs::File через HttpFs-адаптер движка.
pub trait HttpFs {
    fn open_incomplete(&mut self, path: &str) -> Option<Box<dyn Write + Send>>;
    fn rename(&mut self, from: &str, to: &str) -> bool;
    fn remove(&mut self, path: &str);
}

/// Движковые эффекты HTTP (C: Msg, Cbuf_AddText, cvar'ы, CL_ProcessFile).
pub trait HttpFx {
    fn msg(&mut self, s: &str);
    fn cbuf_add(&mut self, s: &str);
    fn set_cvar_float(&mut self, name: &str, v: f32);
    fn process_file(&mut self, success: bool, path: &str);
    fn frametime(&self) -> f32;
    fn cvar_string(&self, name: &str) -> String;
    fn cvar_int(&self, name: &str) -> i32;
    fn cvar_float(&self, name: &str) -> f32 {
        self.cvar_int(name) as f32
    }
}

pub struct HttpFile {
    pub server_idx: Option<usize>,
    pub path: String,
    pub size: i32,
    pub downloaded: i32,
    pub lastchecksize: i32,
    pub checktime: f32,
    pub blocktime: f32,
    pub id: i32,
    pub state: ConnState,
    pub process: bool,
    pub resolved: Option<NetAdr>,
    transport: Option<Box<dyn TcpLike>>,
    sink: Option<Box<dyn Write + Send>>,
}

impl HttpFile {
    pub fn new(path: &str, size: i32, process: bool, server_idx: Option<usize>) -> HttpFile {
        HttpFile {
            server_idx,
            path: path.to_string(),
            size,
            downloaded: 0,
            lastchecksize: 0,
            checktime: 0.0,
            blocktime: 0.0,
            id: 0,
            state: ConnState::Free,
            process,
            resolved: None,
            transport: None,
            sink: None,
        }
    }
    fn close_all(&mut self) {
        if let Some(mut t) = self.transport.take() {
            t.close();
        }
        self.sink = None;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpRunOutcome {
    /// Очередь пуста.
    Idle,
    /// Ждём следующего кадра (wouldblock / resolve pending / connect in-progress).
    Waiting,
    /// Файл завершён (успех).
    Finished,
    /// Файл завершён с ошибкой (удалён из очереди).
    FailedRemoved,
    /// Ошибка: переключились на следующий сервер, файл остался первым.
    NextServer,
}

/// C: `HTTP_ParseURL` — ищет "http://" где угодно в строке,
/// хост до ':'/'/'/CR/LF, порт atoi или 80, путь (с ведущим '/') до CR/LF.
pub fn http_parse_url(url: &str) -> Option<HttpServer> {
    let start = url.find("http://")? + 7;
    let rest = &url[start..];
    let host_end = rest
        .find(|c| c == ':' || c == '/' || c == '\r' || c == '\n')
        .unwrap_or(rest.len());
    let host = &rest[..host_end];
    if host.len() > 256 {
        return None;
    }
    let mut idx = host_end;
    let port: i32 = if rest.as_bytes().get(idx) == Some(&b':') {
        idx += 1;
        let p = c_atoi(&rest[idx..]);
        while idx < rest.len() {
            let c = rest.as_bytes()[idx] as char;
            if c == '/' || c == '\r' || c == '\n' {
                break;
            }
            idx += 1;
        }
        p
    } else {
        80
    };
    let path_start = idx;
    let mut path_end = path_start;
    while path_end < rest.len() {
        let c = rest.as_bytes()[path_end] as char;
        if c == '\r' || c == '\n' {
            break;
        }
        path_end += 1;
    }
    let path = &rest[path_start..path_end];
    if path.len() > 1024 {
        return None;
    }
    Some(HttpServer {
        host: host.to_string(),
        port,
        path: path.to_string(),
        needfree: false,
    })
}

/// C: запрос в HTTP_Run:
/// `GET {server.path}{file.path} HTTP/1.0\r\nHost: {host}\r\nUser-Agent: {ua}\r\n\r\n`
pub fn http_format_request(server: &HttpServer, file_path: &str, user_agent: &str) -> String {
    format!(
        "GET {}{} HTTP/1.0\r\nHost: {}\r\nUser-Agent: {}\r\n\r\n",
        server.path, file_path, server.host, user_agent
    )
}

// DEDUP(cross-batch): Q_pretifymem — common.c; здесь приближённая версия.
pub fn pretifymem(size: i32) -> String {
    let s = size as i64;
    if s < 1024 {
        format!("{} B", s)
    } else if s < 1024 * 1024 {
        format!("{:.1} KB", s as f64 / 1024.0)
    } else {
        format!("{:.1} MB", s as f64 / (1024.0 * 1024.0))
    }
}

/// Разбор заголовка ответа (C: поиск "\r\n\r\n", "200 OK", "Content-Length: ").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpHeader {
    NeedMore,
    BadResponse,
    Ok { content_length: Option<i32>, body_start: usize },
}

pub fn http_parse_header(buf: &[u8]) -> HttpHeader {
    let text = String::from_utf8_lossy(buf);
    let pos = match text.find("\r\n\r\n") {
        Some(p) => p,
        None => return HttpHeader::NeedMore,
    };
    if !text[..pos].contains("200 OK") {
        return HttpHeader::BadResponse;
    }
    let lower = text[..pos].to_lowercase();
    let content_length = lower.find("content-length: ").map(|i| {
        c_atoi(&text[i + 16..])
    });
    HttpHeader::Ok {
        content_length,
        body_start: pos + 4,
    }
}

/// HTTP-состояние движка (C: статик `http`, downloadfileid/downloadcount).
pub struct HttpDownloader {
    pub servers: Vec<HttpServer>,
    pub files: VecDeque<HttpFile>,
    /// http.buf целиком; header_size — уже принятые байты заголовка.
    pub header_buf: Vec<u8>,
    pub header_size: usize,
    pub query: Vec<u8>,
    pub bytes_sent: usize,
    pub downloadfileid: i32,
    pub downloadcount: i32,
    pub resolve_cache: NsResolveCache,
    pub resolver: Box<dyn HostResolver + Send>,
}

impl Default for HttpDownloader {
    fn default() -> Self {
        HttpDownloader::new()
    }
}

impl HttpDownloader {
    pub fn new() -> HttpDownloader {
        HttpDownloader {
            servers: Vec::new(),
            files: VecDeque::new(),
            header_buf: Vec::new(),
            header_size: 0,
            query: Vec::new(),
            bytes_sent: 0,
            downloadfileid: 0,
            downloadcount: 0,
            resolve_cache: NsResolveCache::new(),
            resolver: Box::new(StdResolver),
        }
    }

    /// C: `HTTP_AddCustomServer` — сервер в голову списка, needfree=true.
    pub fn add_custom_server(&mut self, url: &str, fx: &mut dyn HttpFx) {
        match http_parse_url(url) {
            None => fx.msg(&format!("\"{}\" is not valid url!\n", url)),
            Some(mut s) => {
                s.needfree = true;
                self.servers.insert(0, s);
            }
        }
    }

    /// Серверы из fastdl.txt добавляются в хвост (HTTP_Init).
    pub fn add_server(&mut self, s: HttpServer) {
        self.servers.push(s);
    }

    /// Разбор fastdl.txt: токены через пробелы (COM_ParseFile упрощённо).
    pub fn parse_fastdl_text(&mut self, text: &str) -> usize {
        let mut added = 0;
        for tok in text.split_whitespace() {
            if let Some(s) = http_parse_url(tok) {
                self.servers.push(s);
                added += 1;
            }
        }
        added
    }

    /// C: `HTTP_ClearCustomServers` — не трогать, пока есть файлы.
    pub fn clear_custom_servers(&mut self) {
        if !self.files.is_empty() {
            return;
        }
        while self
            .servers
            .first()
            .map(|s| s.needfree)
            .unwrap_or(false)
        {
            self.servers.remove(0);
        }
    }

    /// C: `HTTP_AddDownload` — в хвост очереди, id = last+1 или 0.
    pub fn add_download(&mut self, path: &str, size: i32, process: bool) {
        let server_idx = if self.servers.is_empty() {
            None
        } else {
            Some(0)
        };
        let mut f = HttpFile::new(path, size, process, server_idx);
        f.id = self.files.back().map(|b| b.id + 1).unwrap_or(0);
        self.files.push_back(f);
    }

    /// C: `HTTP_List_f` — строки для консоли.
    pub fn list_lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        for file in &self.files {
            if file.id == -1 {
                out.push("\t(empty)\n".to_string());
            } else if let Some(idx) = file.server_idx {
                if let Some(s) = self.servers.get(idx) {
                    out.push(format!(
                        "\t{} {} http://{}:{}/{}{} {}\n",
                        file.id,
                        file.state.code(),
                        s.host,
                        s.port,
                        s.path,
                        file.path,
                        file.downloaded
                    ));
                } else {
                    out.push(format!(
                        "\t{} {} (no server) {}\n",
                        file.id,
                        file.state.code(),
                        file.path
                    ));
                }
            } else {
                out.push(format!(
                    "\t{} {} (no server) {}\n",
                    file.id,
                    file.state.code(),
                    file.path
                ));
            }
        }
        out
    }

    /// C: `HTTP_ResetProcessState`.
    pub fn reset_process_state(&mut self) {
        for f in &mut self.files {
            f.process = false;
        }
    }

    /// C: `HTTP_Clear_f` — закрыть всё, сбросить счётчики.
    pub fn clear_all(&mut self) {
        for mut f in self.files.drain(..) {
            f.close_all();
        }
        self.downloadfileid = 0;
        self.downloadcount = 0;
    }

    /// C: `HTTP_Shutdown` хвост: clear + освободить все серверы.
    pub fn shutdown(&mut self) {
        self.clear_all();
        self.servers.clear();
    }

    /// C: `HTTP_FreeFile(first, error)`.
    /// Ok(()) — файл удалён из очереди; Err(file) — файл возвращается
    /// первым с state=Free и следующим сервером (HTTP_Run откроет заново).
    /// Не-первый файл в C идёт через отдельную ветку list-хирургии
    /// (фактически недостижимую из вызывающих) — здесь очередь одна.
    fn free_current(
        &mut self,
        mut file: HttpFile,
        error: bool,
        fx: &mut dyn HttpFx,
        fs: &mut dyn HttpFs,
    ) -> Result<(), HttpFile> {
        file.close_all();
        let incname = format!("downloaded/{}.incomplete", file.path);
        if error {
            if let Some(idx) = file.server_idx {
                if file.state > ConnState::Free && idx + 1 < self.servers.len() {
                    file.server_idx = Some(idx + 1);
                    file.state = ConnState::Free;
                    file.resolved = None;
                    return Err(file);
                }
            }
            if fx.cvar_int("http_autoremove") == 1 {
                fs.remove(&incname);
            } else {
                fx.msg(&format!(
                    "HTTP: Cannot download {} from any servers. You may remove {} now\n",
                    file.path, incname
                ));
            }
            if file.process {
                fx.process_file(false, &file.path.clone());
            }
        } else {
            let name = format!("downloaded/{}", file.path);
            fs.rename(&incname, &name);
            if file.process {
                fx.process_file(true, &name);
            } else {
                fx.msg(&format!(
                    "HTTP: Successfully downloaded {}, processing disabled!\n",
                    name
                ));
            }
        }
        fx.set_cvar_float("scr_download", -1.0);
        Ok(())
    }

    /// Обёртка для terminal-выходов run_step: удалён -> outcome,
    /// переход на следующий сервер -> файл назад в голову очереди.
    fn finish(
        &mut self,
        file: HttpFile,
        error: bool,
        fx: &mut dyn HttpFx,
        fs: &mut dyn HttpFs,
        removed_outcome: HttpRunOutcome,
    ) -> HttpRunOutcome {
        match self.free_current(file, error, fx, fs) {
            Ok(()) => removed_outcome,
            Err(f) => {
                self.files.push_front(f);
                HttpRunOutcome::NextServer
            }
        }
    }

    /// C: `HTTP_Cancel_f` — state=Free, поэтому файл удаляется целиком
    /// (перехода на следующий сервер нет).
    pub fn cancel_current(&mut self, fx: &mut dyn HttpFx, fs: &mut dyn HttpFs) -> bool {
        match self.files.pop_front() {
            None => false,
            Some(mut f) => {
                f.state = ConnState::Free;
                match self.free_current(f, true, fx, fs) {
                    Ok(()) => true,
                    Err(f) => {
                        self.files.push_front(f);
                        true
                    }
                }
            }
        }
    }

    /// C: `HTTP_Skip_f` — ошибка с текущим состоянием: следующий сервер.
    pub fn skip_current(&mut self, fx: &mut dyn HttpFx, fs: &mut dyn HttpFs) -> bool {
        match self.files.pop_front() {
            None => false,
            Some(f) => {
                match self.free_current(f, true, fx, fs) {
                    Ok(()) => true,
                    Err(f) => {
                        self.files.push_front(f);
                        true
                    }
                }
            }
        }
    }

    fn progress_cbuf(&self, fx: &mut dyn HttpFx, file: &HttpFile, server: &HttpServer, what: &str) {
        fx.cbuf_add(&format!(
            "menu_connectionprogress dl \"{}\" \"{}{}\" {} {} \"{}\"\n",
            file.path, server.host, server.path, self.downloadfileid, self.downloadcount, what
        ));
    }

    /// C: `HTTP_Run` — один кадр работы единственной активной закачки.
    /// Состояния двигаются по enum connectionstate в том же порядке;
    /// сетевой ввод/вывод и файл — через трейты.
    pub fn run_step(
        &mut self,
        fx: &mut dyn HttpFx,
        fs: &mut dyn HttpFs,
        tcp: &mut dyn TcpFactory,
    ) -> HttpRunOutcome {
        let mut file = match self.files.pop_front() {
            None => return HttpRunOutcome::Idle,
            Some(f) => f,
        };
        if file.id == -1 {
            self.files.push_front(file);
            return HttpRunOutcome::Idle;
        }
        let server = match file.server_idx.and_then(|i| self.servers.get(i).cloned()) {
            None => {
                fx.msg(&format!("HTTP: No servers to download {}!\n", file.path));
                return self.finish(file, true, fx, fs, HttpRunOutcome::FailedRemoved);
            }
            Some(s) => s,
        };

        // Открыть файл .incomplete (C: state==0 ветка по !curfile->file).
        if file.sink.is_none() {
            fx.msg(&format!(
                "HTTP: Starting download {} from {}\n",
                file.path, server.host
            ));
            self.progress_cbuf(fx, &file, &server, "(starting)");
            let name = format!("downloaded/{}.incomplete", file.path);
            match fs.open_incomplete(&name) {
                None => {
                    fx.msg(&format!("HTTP: Cannot open {}!\n", name));
                    return self.finish(file, true, fx, fs, HttpRunOutcome::FailedRemoved);
                }
                Some(sink) => {
                    file.sink = Some(sink);
                    file.state = ConnState::Opened;
                    file.blocktime = 0.0;
                    file.downloaded = 0;
                    file.lastchecksize = 0;
                    file.checktime = 0.0;
                }
            }
        }

        if file.state < ConnState::Socket {
            file.transport = Some(tcp.create());
            file.state = ConnState::Socket;
        }

        if file.state < ConnState::NsResolved {
            let query = format!("{}:{}", server.host, server.port);
            let mut adr = NetAdr::default();
            let code = net_string_to_adr_nb_out(
                &query,
                &mut adr,
                self.resolver.as_ref(),
                &mut self.resolve_cache,
            );
            if code == 2 {
                self.files.push_front(file);
                return HttpRunOutcome::Waiting;
            }
            if code == 0 {
                fx.msg(&format!(
                    "HTTP: Failed to resolve server address for {}!\n",
                    server.host
                ));
                return self.finish(file, true, fx, fs, HttpRunOutcome::FailedRemoved);
            }
            file.resolved = Some(adr);
            file.state = ConnState::NsResolved;
        }

        if file.state < ConnState::Connected {
            let to = file.resolved.unwrap();
            let tr = file.transport.as_mut().expect("transport created");
            match tr.connect(&to) {
                Ok(()) => file.state = ConnState::Connected,
                Err(ConnectError::InProgress) => {
                    file.state = ConnState::Connected;
                    self.files.push_front(file);
                    return HttpRunOutcome::Waiting;
                }
                Err(ConnectError::Failed(e)) => {
                    fx.msg(&format!("HTTP: Cannot connect to server: {}\n", e.message()));
                    return self.finish(file, true, fx, fs, HttpRunOutcome::FailedRemoved);
                }
            }
        }

        if file.state < ConnState::Request {
            let ua = fx.cvar_string("http_useragent");
            self.query = http_format_request(&server, &file.path, &ua).into_bytes();
            self.header_buf.clear();
            self.header_size = 0;
            self.bytes_sent = 0;
            file.state = ConnState::Request;
        }

        let timeout = fx.cvar_float("http_timeout");
        let frametime = fx.frametime();

        if file.state < ConnState::RequestSent {
            while self.bytes_sent < self.query.len() {
                self.progress_cbuf(fx, &file, &server, "(sending request)");
                let tr = file.transport.as_mut().expect("transport");
                let chunk = self.query[self.bytes_sent..].to_vec();
                match tr.send(&chunk) {
                    Ok(0) => {
                        // C зациклился бы; здесь — как wouldblock.
                        file.blocktime += frametime;
                        if file.blocktime > timeout {
                            fx.msg(&format!(
                                "HTTP: Timeout on request send:\n{}\n",
                                String::from_utf8_lossy(&self.query)
                            ));
                            return self.finish(
                                file,
                                true,
                                fx,
                                fs,
                                HttpRunOutcome::FailedRemoved,
                            );
                        }
                        self.files.push_front(file);
                        return HttpRunOutcome::Waiting;
                    }
                    Ok(n) => {
                        self.bytes_sent += n.min(chunk.len());
                        file.blocktime = 0.0;
                    }
                    Err(NetError::WouldBlock) | Err(NetError::NotConnected) => {
                        file.blocktime += frametime;
                        if file.blocktime > timeout {
                            fx.msg(&format!(
                                "HTTP: Timeout on request send:\n{}\n",
                                String::from_utf8_lossy(&self.query)
                            ));
                            return self.finish(
                                file,
                                true,
                                fx,
                                fs,
                                HttpRunOutcome::FailedRemoved,
                            );
                        }
                        self.files.push_front(file);
                        return HttpRunOutcome::Waiting;
                    }
                    Err(e) => {
                        fx.msg(&format!("HTTP: Failed to send request: {}\n", e.message()));
                        return self.finish(file, true, fx, fs, HttpRunOutcome::FailedRemoved);
                    }
                }
            }
            fx.msg("HTTP: Request sent!\n");
            self.header_buf.clear();
            file.state = ConnState::RequestSent;
        }

        // Приём: дренируем сокет в этом же вызове (C while(pRecv>0)).
        let mut frame_dt = frametime;
        let mut recv_issue: Option<NetError> = None;
        let mut eof = false;
        let mut buf = vec![0u8; HTTP_BUFSIZ];
        loop {
            let tr = match file.transport.as_mut() {
                Some(t) => t,
                None => break,
            };
            match tr.recv(&mut buf) {
                Ok(0) => {
                    eof = true;
                    break;
                }
                Ok(n) => {
                    file.blocktime = 0.0;
                    let chunk = buf[..n].to_vec();
                    if file.state < ConnState::ResponseReceived {
                        let header_before = self.header_size;
                        self.header_buf.extend_from_slice(&chunk);
                        match http_parse_header(&self.header_buf.clone()) {
                            HttpHeader::NeedMore => {}
                            HttpHeader::BadResponse => {
                                let shown = String::from_utf8_lossy(&self.header_buf).to_string();
                                fx.msg(&format!("HTTP: Bad response:\n{}\n", shown));
                                return self.finish(
                                    file,
                                    true,
                                    fx,
                                    fs,
                                    HttpRunOutcome::FailedRemoved,
                                );
                            }
                            HttpHeader::Ok {
                                content_length,
                                body_start,
                            } => {
                                fx.msg("HTTP: Got response!\n");
                                if let Some(size) = content_length {
                                    fx.msg(&format!("HTTP: File size is {}\n", size));
                                    self.progress_cbuf(
                                        fx,
                                        &file,
                                        &server,
                                        &format!("(file size is {})", pretifymem(size)),
                                    );
                                    if file.size != -1 && file.size != size {
                                        fx.msg("HTTP: Server reports wrong file size!\n");
                                    }
                                    file.size = size;
                                }
                                if file.size == -1 {
                                    fx.msg("HTTP: File size is unknown!\n");
                                    return self.finish(
                                        file,
                                        true,
                                        fx,
                                        fs,
                                        HttpRunOutcome::FailedRemoved,
                                    );
                                }
                                file.state = ConnState::ResponseReceived;
                                if body_start > header_before {
                                    let from = body_start - header_before;
                                    if from < chunk.len() {
                                        let body = &chunk[from..];
                                        let written = file
                                            .sink
                                            .as_mut()
                                            .map(|s| s.write(body).unwrap_or(0))
                                            .unwrap_or(0);
                                        if written != body.len() {
                                            fx.msg(&format!(
                                                "HTTP: Write failed for {}!\n",
                                                file.path
                                            ));
                                            file.state = ConnState::Free;
                                            return self.finish(
                                                file,
                                                true,
                                                fx,
                                                fs,
                                                HttpRunOutcome::FailedRemoved,
                                            );
                                        }
                                        file.downloaded += written as i32;
                                    }
                                }
                            }
                        }
                        self.header_size += n;
                    } else {
                        let written = file
                            .sink
                            .as_mut()
                            .map(|s| s.write(&chunk).unwrap_or(0))
                            .unwrap_or(0);
                        if written != chunk.len() {
                            fx.msg(&format!("HTTP: Write failed for {}!\n", file.path));
                            file.state = ConnState::Free;
                            return self.finish(
                                file,
                                true,
                                fx,
                                fs,
                                HttpRunOutcome::FailedRemoved,
                            );
                        }
                        file.downloaded += written as i32;
                        file.lastchecksize += written as i32;
                        file.checktime += frame_dt;
                        frame_dt = 0.0; // только первая итерация добавляет время
                        if file.checktime > 5.0 {
                            file.checktime = 0.0;
                            let kbps = file.lastchecksize as f32 / (5.0 * 1024.0);
                            fx.msg(&format!("HTTP: {} KB/s\n", kbps));
                            self.progress_cbuf(
                                fx,
                                &file,
                                &server,
                                &format!(
                                    "(file size is {}, speed is {:.2} KB/s)",
                                    pretifymem(file.size),
                                    kbps
                                ),
                            );
                            file.lastchecksize = 0;
                        }
                    }
                }
                Err(NetError::WouldBlock) => break,
                Err(e) => {
                    recv_issue = Some(e);
                    break;
                }
            }
        }

        if file.size > 0 {
            let pct = file.downloaded as f32 / file.size as f32 * 100.0;
            fx.set_cvar_float("scr_download", pct);
        }
        if file.size > 0 && file.downloaded >= file.size {
            return self.finish(file, false, fx, fs, HttpRunOutcome::Finished);
        }
        if let Some(e) = &recv_issue {
            fx.msg(&format!(
                "HTTP: Problem downloading {}:\n{}\n",
                file.path,
                e.message()
            ));
        } else if eof {
            fx.msg(&format!(
                "HTTP: Problem downloading {}:\n{}\n",
                file.path,
                "Connection closed"
            ));
        } else {
            file.blocktime += frametime;
        }
        file.checktime += frame_dt;

        if file.blocktime > timeout {
            fx.msg("HTTP: Timeout on receiving data!\n");
            return self.finish(file, true, fx, fs, HttpRunOutcome::FailedRemoved);
        }
        self.files.push_front(file);
        HttpRunOutcome::Waiting
    }
}

// ============================================================================
// Тесты
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io::Cursor;

    struct FakeResolver;
    impl HostResolver for FakeResolver {
        fn resolve_ipv4(&self, host: &str) -> Option<[u8; 4]> {
            match host {
                "example.test" => Some([93, 184, 216, 34]),
                "localhost" => Some([127, 0, 0, 1]),
                _ => None,
            }
        }
    }

    #[derive(Default)]
    struct TestEngine {
        vars: HashMap<String, String>,
        modified: HashMap<String, bool>,
        dedicated: bool,
        sv: bool,
        cl: bool,
        realtime: f64,
        developer_v: i32,
        rand_v: i32,
        msgs: Vec<String>,
        processed: Vec<(bool, String)>,
        cbufs: Vec<String>,
        floats_set: Vec<(String, f32)>,
        frame: f32,
    }

    impl TestEngine {
        fn new() -> TestEngine {
            let mut e = TestEngine {
                frame: 0.016,
                ..Default::default()
            };
            e.vars.insert("ip".into(), "localhost".into());
            e.vars.insert("port".into(), "27015".into());
            e.vars.insert("clientport".into(), "27005".into());
            e.vars.insert("http_useragent".into(), "xash3d".into());
            e.vars.insert("http_autoremove".into(), "1".into());
            e.vars.insert("http_timeout".into(), "45".into());
            e
        }
        fn set_cvar_int(&mut self, k: &str, v: i32) {
            self.vars.insert(k.into(), v.to_string());
        }
    }

    impl EngineNet for TestEngine {
        fn is_dedicated(&self) -> bool {
            self.dedicated
        }
        fn sv_active(&self) -> bool {
            self.sv
        }
        fn cl_active(&self) -> bool {
            self.cl
        }
        fn var_int(&self, n: &str) -> i32 {
            self.vars.get(n).and_then(|s| s.parse().ok()).unwrap_or(0)
        }
        fn var_string(&self, n: &str) -> String {
            self.vars.get(n).cloned().unwrap_or_default()
        }
        fn var_float(&self, n: &str) -> f32 {
            self.vars
                .get(n)
                .and_then(|s| s.parse().ok())
                .unwrap_or(0.0)
        }
        fn var_modified(&self, n: &str) -> bool {
            self.modifieds(n)
        }
        fn clear_var_modified(&mut self, n: &str) {
            self.modified.insert(n.into(), false);
        }
        fn set_var_float(&mut self, n: &str, v: f32) {
            self.floats_set.push((n.into(), v));
            self.vars.insert(n.into(), format!("{}", v));
        }
        fn hostname(&self) -> String {
            "testhost".to_string()
        }
        fn realtime(&self) -> f64 {
            self.realtime
        }
        fn developer(&self) -> i32 {
            self.developer_v
        }
        fn random_long(&self, _min: i32, _max: i32) -> i32 {
            self.rand_v
        }
        fn msg(&mut self, s: &str) {
            self.msgs.push(s.to_string());
        }
    }

    impl TestEngine {
        fn modifieds(&self, n: &str) -> bool {
            self.modified.get(n).copied().unwrap_or(false)
        }
    }

    impl HttpFx for TestEngine {
        fn msg(&mut self, s: &str) {
            self.msgs.push(s.to_string());
        }
        fn cbuf_add(&mut self, s: &str) {
            self.cbufs.push(s.to_string());
        }
        fn set_cvar_float(&mut self, n: &str, v: f32) {
            self.floats_set.push((n.into(), v));
        }
        fn process_file(&mut self, success: bool, path: &str) {
            self.processed.push((success, path.to_string()));
        }
        fn frametime(&self) -> f32 {
            self.frame
        }
        fn cvar_string(&self, n: &str) -> String {
            self.var_string(n)
        }
        fn cvar_int(&self, n: &str) -> i32 {
            self.var_int(n)
        }
    }

    struct MemFs {
        files: HashMap<String, Vec<u8>>,
        renamed: Vec<(String, String)>,
        removed: Vec<String>,
        fail_open: bool,
        // Курсор пишет в Vec через общий владелец ниже (MemSink).
        last_sink: Option<Cursor<Vec<u8>>>,
    }

    // Sink, пишущий в HashMap через имя файла нельзя без Rc<RefCell>;
    // тесты держат sink сам и проверяют содержимое через downloader-пути,
    // поэтому MemFs.open_incomplete возвращает Cursor в именованной
    // внутренней памяти теста через thread-локальный захват не делаем:
    // вместо этого sink — Cursor, а тест после run_step не может его
    // достать. Для проверяемости используем отдельный тип ниже.
    struct MemSink {
        buf: Vec<u8>,
    }
    impl Write for MemSink {
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
            self.buf.extend_from_slice(data);
            Ok(data.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    // MemFs хранит готовые sink'и не может; sink'и у файлов downloader'а.
    // Для тестов успешной закачки проверяем downloaded/renamed/process.

    impl HttpFs for MemFs {
        fn open_incomplete(&mut self, path: &str) -> Option<Box<dyn Write + Send>> {
            if self.fail_open {
                return None;
            }
            self.files.entry(path.to_string()).or_default();
            Some(Box::new(MemSink { buf: Vec::new() }))
        }
        fn rename(&mut self, from: &str, to: &str) -> bool {
            self.renamed.push((from.into(), to.into()));
            true
        }
        fn remove(&mut self, path: &str) {
            self.removed.push(path.into());
        }
    }

    fn memfs() -> MemFs {
        MemFs {
            files: HashMap::new(),
            renamed: Vec::new(),
            removed: Vec::new(),
            fail_open: false,
            last_sink: None,
        }
    }

    // ---- адреса --------------------------------------------------------

    #[test]
    fn adr_format_ip_and_loopback() {
        let a = NetAdr::ip([192, 168, 1, 5], 27015);
        assert_eq!(a.adr_to_string().unwrap(), "192.168.1.5:27015");
        assert_eq!(a.base_adr_to_string().unwrap(), "192.168.1.5");
        assert_eq!(a.port_host(), 27015);
        let l = NetAdr::loopback();
        assert_eq!(l.adr_to_string().unwrap(), "loopback");
        assert!(l.is_local_address());
        assert!(NetAdr::broadcast(27005).adr_to_string().is_none());
        assert!(NetAdr::default().adr_to_string().is_none());
    }

    #[test]
    fn compare_semantics_including_broadcast_quirk() {
        let a = NetAdr::ip([1, 2, 3, 4], 80);
        let b = NetAdr::ip([1, 2, 3, 4], 81);
        assert!(a.equal_base_adr(&b));
        assert!(!a.equal_adr(&b));
        assert!(NetAdr::loopback().equal_adr(&NetAdr::loopback()));
        let bc = NetAdr::broadcast(80);
        assert!(!bc.equal_adr(&bc), "C: bad address type -> false");
    }

    #[test]
    fn string_to_adr_numeric_and_ports() {
        let r = FakeResolver;
        let a = net_string_to_adr("192.246.40.70:28000", &r).unwrap();
        assert_eq!(a.ty, NetAdrType::Ip);
        assert_eq!(a.ip, [192, 246, 40, 70]);
        assert_eq!(a.port_host(), 28000);
        let a = net_string_to_adr("127.0.0.1", &r).unwrap();
        assert_eq!(a.port_host(), 0);
        // localhost целиком -> loopback; localhost:port -> резолв в IP (C).
        assert_eq!(
            net_string_to_adr("LOCALHOST", &r).unwrap().ty,
            NetAdrType::Loopback
        );
        let a = net_string_to_adr("localhost:27015", &r).unwrap();
        assert_eq!(a.ty, NetAdrType::Ip);
        assert_eq!(a.ip, [127, 0, 0, 1]);
        assert_eq!(a.port_host(), 27015);
        // hostname через resolver.
        let a = net_string_to_adr("example.test:9", &r).unwrap();
        assert_eq!(a.ip, [93, 184, 216, 34]);
        assert!(net_string_to_adr("unknown.invalid", &r).is_none());
        // битый числовой адрес: inet_addr -> INADDR_NONE, успех (квирк C).
        let a = net_string_to_adr("999.1.1.1:80", &r).unwrap();
        assert_eq!(a.ip, [255, 255, 255, 255]);
        // порт режется (short): 70000 -> 4464.
        let a = net_string_to_adr("10.0.0.1:70000", &r).unwrap();
        assert_eq!(a.port_host(), 4464);
        // out-версия зануляет адрес при провале.
        let mut out = NetAdr::ip([9, 9, 9, 9], 1);
        assert!(!net_string_to_adr_out("unknown.invalid", &mut out, &r));
        assert_eq!(out, NetAdr::default());
    }

    #[test]
    fn inet_addr_classic_forms() {
        assert_eq!(parse_inet_addr("127.1"), [127, 0, 0, 1]);
        assert_eq!(parse_inet_addr("0x7f000001"), [127, 0, 0, 1]);
        assert_eq!(parse_inet_addr("0300.0250.1.1"), [192, 168, 1, 1]);
        assert_eq!(parse_inet_addr("1.2.3.4.5"), [255, 255, 255, 255]);
    }

    #[test]
    fn ipx_parse_format_roundtrip() {
        let (ipx, port) = parse_ipx_string("01020304:05060708090a:27015").unwrap();
        assert_eq!(ipx, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
        assert_eq!(port, 27015);
        let a = NetAdr::ipx(ipx, port);
        assert_eq!(a.adr_to_string().unwrap(), "01020304:05060708090a:27015");
        let r = FakeResolver;
        let b = net_string_to_adr("01020304:05060708090a:27015", &r).unwrap();
        assert_eq!(b.ty, NetAdrType::Ipx);
        assert!(b.equal_adr(&a));
        assert!(parse_ipx_string("1.2.3.4:80").is_none());
    }

    #[test]
    fn async_resolve_state_machine() {
        let r = FakeResolver;
        let mut cache = NsResolveCache::new();
        let mut adr = NetAdr::default();
        // первый запрос: pending, busy
        assert_eq!(
            net_string_to_adr_nb_out("example.test:27015", &mut adr, &r, &mut cache),
            2
        );
        assert!(cache.busy);
        // повторный, пока busy: pending (даже тот же хост — C проверяет busy первым)
        assert_eq!(
            net_string_to_adr_nb_out("example.test:27015", &mut adr, &r, &mut cache),
            2
        );
        // поток завершил
        cache.complete([93, 184, 216, 34]);
        assert_eq!(
            net_string_to_adr_nb_out("example.test:27015", &mut adr, &r, &mut cache),
            1
        );
        assert_eq!(adr.ip, [93, 184, 216, 34]);
        assert_eq!(adr.port_host(), 27015);
        assert!(cache.hostname.is_empty());
        // числовой адрес NB не зависит от кэша
        assert_eq!(
            net_string_to_adr_nb_out("127.0.0.1:80", &mut adr, &r, &mut cache),
            1
        );
        // провал резолва потока -> 0
        let mut cache2 = NsResolveCache::new();
        assert_eq!(
            net_string_to_adr_nb_out("unknown.invalid", &mut adr, &r, &mut cache2),
            2
        );
        cache2.complete_failed();
        assert_eq!(
            net_string_to_adr_nb_out("unknown.invalid", &mut adr, &r, &mut cache2),
            0
        );
    }

    // ---- loopback ------------------------------------------------------

    #[test]
    fn loopback_ring_cross_and_overflow() {
        let mut pair = LoopbackPair::new();
        let mut buf = [0u8; 64];
        // server -> client (send с Server пишет в канал Client)
        pair.send_packet(NetSrc::Server, b"hello");
        let (from, len) = pair.get_packet(NetSrc::Client, &mut buf).unwrap();
        assert_eq!(from.ty, NetAdrType::Loopback);
        assert_eq!(&buf[..len], b"hello");
        assert!(pair.get_packet(NetSrc::Client, &mut buf).is_none());
        // overflow: >4 пакетов — старейшие пропускаются
        for i in 0..6u8 {
            pair.send_packet(NetSrc::Client, &[i]);
        }
        assert_eq!(pair.backs[NetSrc::Server.index()].pending(), 6);
        let mut got = Vec::new();
        while let Some((_, n)) = pair.get_packet(NetSrc::Server, &mut buf) {
            got.push(buf[0]);
            let _ = n;
        }
        assert_eq!(got, vec![2, 3, 4, 5]);
        pair.clear();
        assert_eq!(pair.backs[0].pending(), 0);
    }

    // ---- lag -----------------------------------------------------------

    #[test]
    fn lag_adjust_converges_and_forces_zero_without_dev() {
        let mut eng = TestEngine::new();
        let mut lag = LagSimulator::new();
        eng.developer_v = D_ERROR;
        eng.vars.insert("fakelag".into(), "100".into());
        // Первый вызов: realtime=1.0 при lasttime=0 -> dt clamp 0.1
        // (при realtime=0 было бы dt=0 и fakelag не сдвинулся бы).
        eng.realtime = 1.0;
        lag.adjust_lag(&mut eng);
        assert!((lag.fakelag - 20.0).abs() < 0.01, "{}", lag.fakelag);
        eng.realtime = 10.0;
        for _ in 0..10 {
            eng.realtime += 1.0; // dt всё равно clamp 0.1
            lag.adjust_lag(&mut eng);
        }
        assert!((lag.fakelag - 100.0).abs() < 0.01, "{}", lag.fakelag);
        // без dev>=3 и fakelag!=0 -> forced zero + cvar set
        eng.developer_v = 0;
        let forced = lag.adjust_lag(&mut eng);
        assert!(forced);
        assert_eq!(lag.fakelag, 0.0);
        assert!(eng.msgs.iter().any(|m| m.contains("dev-mode")));
    }

    #[test]
    fn lag_packet_delivers_after_delay() {
        let mut eng = TestEngine::new();
        eng.developer_v = D_ERROR;
        eng.realtime = 1.0;
        let mut lag = LagSimulator::new();
        lag.fakelag = 100.0; // 100 мс
        let from = NetAdr::loopback();
        // новый пакет ставится в очередь, созревшего нет
        assert!(lag
            .lag_packet(&mut eng, true, NetSrc::Client, &from, b"data")
            .is_none());
        eng.realtime = 1.05;
        assert!(lag
            .lag_packet(&mut eng, false, NetSrc::Client, &from, b"")
            .is_none());
        eng.realtime = 1.2;
        let p = lag
            .lag_packet(&mut eng, false, NetSrc::Client, &from, b"")
            .unwrap();
        assert_eq!(p.data, b"data");
        // fakelag<=0: passthrough и очистка очередей
        lag.fakelag = 0.0;
        lag.add_to_lagged(NetSrc::Client, &from, b"x", 0.0);
        let p = lag
            .lag_packet(&mut eng, true, NetSrc::Client, &from, b"y")
            .unwrap();
        assert_eq!(p.data, b"y");
        assert_eq!(lag.queued(NetSrc::Client), 0);
    }

    #[test]
    fn fakeloss_negative_interval_drops_every_second() {
        let mut eng = TestEngine::new();
        eng.developer_v = D_ERROR;
        eng.vars.insert("fakeloss".into(), "-2".into());
        eng.realtime = 5.0;
        let mut lag = LagSimulator::new();
        lag.fakelag = 0.001; // мс: созревание через 1e-6 c после постановки
        let from = NetAdr::loopback();
        // Интервал 2: losscount 1 -> проходит, 2 -> потеря, 3 -> проходит...
        // Пакет не созревает в том же вызове (receivedtime=curtime >
        // curtime-fakelag/1000), поэтому доставка отстаёт на один
        // прошедший фильтр вызов: время двигаем на 10 мс между вызовами.
        // Потеря возвращается до поиска созревшего (C: return false).
        let mut results = Vec::new();
        for i in 0..6u8 {
            eng.realtime += 0.01;
            let r = lag.lag_packet(&mut eng, true, NetSrc::Server, &from, &[i]);
            results.push(r.map(|p| p.data[0]));
        }
        assert_eq!(results[0], None); // pkt0 в очереди, ещё не созрел
        assert_eq!(results[1], None); // потеря (losscount=2), pkt0 ждёт
        assert_eq!(results[2], Some(0)); // pkt0 созрел, доставлен
        assert_eq!(results[3], None); // потеря (losscount=4)
        assert_eq!(results[4], Some(2)); // pkt2 созрел, доставлен
        assert_eq!(results[5], None); // потеря (losscount=6)
        assert_eq!(lag.queued(NetSrc::Server), 1); // pkt4 ещё в очереди
    }

    // ---- NetSystem ------------------------------------------------------

    #[test]
    fn send_packet_routes_loopback_ip_and_bad_type() {
        let mut eng = TestEngine::new();
        let mut sys = NetSystem::new(false, false);
        sys.init();
        // loopback: client -> server канал
        sys.send_packet(NetSrc::Client, &mut eng, b"ping", &NetAdr::loopback());
        let mut buf = [0u8; 16];
        let (from, n) = sys.get_packet(NetSrc::Server, &mut eng, &mut buf).unwrap();
        assert_eq!(from.ty, NetAdrType::Loopback);
        assert_eq!(&buf[..n], b"ping");
        // IP без сокета — молча ничего
        sys.send_packet(
            NetSrc::Client,
            &mut eng,
            b"x",
            &NetAdr::ip([1, 2, 3, 4], 80),
        );
        // плохой тип (Unused) — лог как в C
        eng.msgs.clear();
        sys.send_packet(NetSrc::Client, &mut eng, b"hello", &NetAdr::unused());
        assert!(eng
            .msgs
            .iter()
            .any(|m| m.contains("bad address type 0")));
        // IPX — стаб: молча
        eng.msgs.clear();
        sys.send_packet(
            NetSrc::Client,
            &mut eng,
            b"x",
            &NetAdr::ipx([0; 10], 80),
        );
        assert!(eng.msgs.is_empty());
    }

    #[test]
    fn get_packet_ip_via_mock_and_oversize_skip() {
        let mut eng = TestEngine::new();
        let mut sys = NetSystem::new(false, false);
        sys.init();
        let mut m = MockUdpSocket::new(NetAdr::ip([127, 0, 0, 1], 27005));
        m.queue_incoming(NetAdr::ip([10, 0, 0, 9], 1234), b"packet!");
        sys.set_ip_socket(NetSrc::Client, Some(Box::new(m)));
        let mut buf = [0u8; 64];
        let (from, n) = sys.get_packet(NetSrc::Client, &mut eng, &mut buf).unwrap();
        assert_eq!(from.ip, [10, 0, 0, 9]);
        assert_eq!(&buf[..n], b"packet!");
        // wouldblock -> None
        assert!(sys.get_packet(NetSrc::Client, &mut eng, &mut buf).is_none());
        // oversize (ровно NET_MAX_PAYLOAD) пропускается как в C
        let mut sys2 = NetSystem::new(false, false);
        sys2.init();
        let mut m2 = MockUdpSocket::new(NetAdr::ip([127, 0, 0, 1], 1));
        m2.queue_incoming(NetAdr::ip([1, 1, 1, 1], 2), &vec![7u8; NET_MAX_PAYLOAD]);
        sys2.set_ip_socket(NetSrc::Client, Some(Box::new(m2)));
        assert!(sys2.get_packet(NetSrc::Client, &mut eng, &mut buf).is_none());
        assert!(eng.msgs.iter().any(|s| s.contains("oversize")));
    }

    #[test]
    fn send_packet_to_ip_mock_logs_sent_and_wouldblock_silent() {
        let mut eng = TestEngine::new();
        let mut sys = NetSystem::new(false, false);
        sys.init();
        sys.set_ip_socket(
            NetSrc::Server,
            Some(Box::new(MockUdpSocket::new(NetAdr::ip([0, 0, 0, 0], 27015)))),
        );
        // сообщение showpackets для OOB
        eng.vars.insert("net_showpackets".into(), "1".into());
        sys.send_packet(
            NetSrc::Server,
            &mut eng,
            &[0xFF, 0xFF, 0xFF, 0xFF, 1],
            &NetAdr::ip([5, 6, 7, 8], 27005),
        );
        assert!(eng.msgs.iter().any(|m| m.contains("send packet")));
        // socket error при send -> лог
        let mut m = MockUdpSocket::new(NetAdr::ip([0, 0, 0, 0], 1));
        m.fail_send = Some(NetError::Other("boom".into()));
        sys.set_ip_socket(NetSrc::Server, Some(Box::new(m)));
        eng.msgs.clear();
        sys.send_packet(
            NetSrc::Server,
            &mut eng,
            b"zz",
            &NetAdr::ip([5, 6, 7, 8], 9),
        );
        assert!(eng.msgs.iter().any(|m| m.contains("boom")));
    }

    #[test]
    fn std_udp_loopback_roundtrip() {
        let r = FakeResolver;
        let mut a = bind_std_udp("127.0.0.1", PORT_ANY, &r).expect("bind a");
        let mut b = bind_std_udp("127.0.0.1", PORT_ANY, &r).expect("bind b");
        let a_addr = a.local_addr().unwrap();
        assert_ne!(a_addr.port_host(), 0);
        b.send_to(b"roundtrip", &a_addr).unwrap();
        let mut buf = [0u8; 64];
        let (n, from) = a.recv_from(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"roundtrip");
        assert_eq!(from.port_host(), b.local_addr().unwrap().port_host());
    }

    #[test]
    fn config_opens_sockets_and_dedicated_error() {
        // Не-dedicated: factory даёт сокеты, порт из cvar.
        struct CountFactory {
            binds: Vec<(String, i32)>,
        }
        impl UdpFactory for CountFactory {
            fn bind_udp(
                &mut self,
                interface: &str,
                port: i32,
            ) -> Option<Box<dyn UdpSocket>> {
                self.binds.push((interface.into(), port));
                Some(Box::new(MockUdpSocket::new(NetAdr::ip(
                    [127, 0, 0, 1],
                    port.max(0) as u16,
                ))))
            }
        }
        let mut eng = TestEngine::new();
        let mut sys = NetSystem::new(false, false);
        sys.init();
        let mut f = CountFactory { binds: Vec::new() };
        sys.config(true, false, &mut eng, &mut f).unwrap();
        assert!(sys.has_ip_socket(NetSrc::Server));
        assert!(sys.has_ip_socket(NetSrc::Client));
        assert!(f.binds.iter().any(|(_, p)| *p == 27015));
        assert!(f.binds.iter().any(|(_, p)| *p == 27005));
        // не-multiplayer закрывает сокеты
        sys.config(false, false, &mut eng, &mut f).unwrap();
        assert!(!sys.has_ip_socket(NetSrc::Server));
        // dedicated + bind fail -> Err (Host_Error)
        struct FailFactory;
        impl UdpFactory for FailFactory {
            fn bind_udp(&mut self, _i: &str, _p: i32) -> Option<Box<dyn UdpSocket>> {
                None
            }
        }
        let mut eng2 = TestEngine::new();
        eng2.dedicated = true;
        let mut sys2 = NetSystem::new(false, false);
        sys2.init();
        let mut ff = FailFactory;
        let err = sys2.config(true, false, &mut eng2, &mut ff);
        assert!(err.is_err());
        assert!(err.unwrap_err().contains("dedicated server IP port"));
    }

    #[test]
    fn config_early_return_when_active() {
        let mut eng = TestEngine::new();
        eng.sv = true;
        let mut sys = NetSystem::new(false, false);
        sys.init();
        sys.old_config = true;
        struct PanicFactory;
        impl UdpFactory for PanicFactory {
            fn bind_udp(&mut self, _i: &str, _p: i32) -> Option<Box<dyn UdpSocket>> {
                panic!("factory must not be called on early return");
            }
        }
        let mut f = PanicFactory;
        sys.config(true, false, &mut eng, &mut f).unwrap();
    }

    #[test]
    fn get_local_address_from_socket_port() {
        let mut eng = TestEngine::new();
        let mut sys = NetSystem::new(false, false);
        sys.set_ip_socket(
            NetSrc::Server,
            Some(Box::new(MockUdpSocket::new(NetAdr::ip(
                [127, 0, 0, 1],
                27015,
            )))),
        );
        sys.get_local_address(&mut eng, &FakeResolver);
        // hostname "testhost" не резолвится FakeResolver'ом -> адрес нулевой,
        // но порт подставлен из getsockname; тип остался Unused (C-квирк,
        // NET_StringToAdr результат игнорируется).
        assert_eq!(sys.local.port_host(), 27015);
        // noip путь
        let mut sys2 = NetSystem::new(true, false);
        sys2.get_local_address(&mut eng, &FakeResolver);
        assert_eq!(sys2.local, NetAdr::default());
    }

    #[test]
    fn wsa_table_spot_checks() {
        assert_eq!(wsa_error_string(WSAEWOULDBLOCK), "WSAEWOULDBLOCK");
        assert_eq!(wsa_error_string(10053), "WSWSAECONNABORTEDAEINTR");
        assert_eq!(wsa_error_string(99999), "NO ERROR");
    }

    #[test]
    fn routes_and_oob() {
        assert_eq!(send_route(NetAdrType::Loopback), SendRoute::Loopback);
        assert_eq!(send_route(NetAdrType::Broadcast), SendRoute::Ip);
        assert_eq!(send_route(NetAdrType::BroadcastIpx), SendRoute::Ipx);
        assert_eq!(send_route(NetAdrType::Unused), SendRoute::BadType);
        assert!(is_oob_packet(&[0xFF, 0xFF, 0xFF, 0xFF]));
        assert!(!is_oob_packet(&[0xFF, 0xFF]));
        assert!(!is_oob_packet(b"abcd"));
    }

    // ---- HTTP ----------------------------------------------------------

    #[test]
    fn http_parse_url_variants() {
        let s = http_parse_url("http://fastdl.example.com/maps/de_dust.bsp").unwrap();
        assert_eq!(s.host, "fastdl.example.com");
        assert_eq!(s.port, 80);
        assert_eq!(s.path, "/maps/de_dust.bsp");
        let s = http_parse_url("xx http://host.test:8080/path").unwrap();
        assert_eq!(s.port, 8080);
        assert_eq!(s.path, "/path");
        let s = http_parse_url("http://host.test").unwrap();
        assert_eq!(s.path, "");
        assert_eq!(s.port, 80);
        assert!(http_parse_url("ftp://host/path").is_none());
        assert!(http_parse_url("nope").is_none());
    }

    #[test]
    fn http_request_and_header_parse() {
        let srv = HttpServer {
            host: "h.test".into(),
            port: 80,
            path: "/dl".into(),
            needfree: false,
        };
        assert_eq!(
            http_format_request(&srv, "/file.bsp", "xash3d"),
            "GET /dl/file.bsp HTTP/1.0\r\nHost: h.test\r\nUser-Agent: xash3d\r\n\r\n"
        );
        match http_parse_header(b"HTTP/1.0 200 OK\r\nContent-Length: 123\r\n\r\nbody!") {
            HttpHeader::Ok {
                content_length,
                body_start,
            } => {
                assert_eq!(content_length, Some(123));
                // "HTTP/1.0 200 OK\r\n" (17) + "Content-Length: 123\r\n" (21)
                // + "\r\n" (2) = 40: индекс первого байта тела.
                assert_eq!(body_start, 40);
            }
            other => panic!("expected Ok, got {:?}", other),
        }
        assert_eq!(
            http_parse_header(b"HTTP/1.0 404 Not Found\r\n\r\n"),
            HttpHeader::BadResponse
        );
        assert_eq!(http_parse_header(b"HTTP/1.0 200 OK\r"), HttpHeader::NeedMore);
        // регистронезависимый Content-Length (Q_stristr)
        match http_parse_header(b"HTTP/1.0 200 OK\r\nCONTENT-LENGTH: 7\r\n\r\n") {
            HttpHeader::Ok { content_length, .. } => assert_eq!(content_length, Some(7)),
            other => panic!("expected Ok, got {:?}", other),
        }
    }

    fn dl_with_server() -> HttpDownloader {
        let mut d = HttpDownloader::new();
        d.resolver = Box::new(FakeResolver);
        d.add_server(HttpServer {
            host: "example.test".into(),
            port: 80,
            path: "/dl".into(),
            needfree: false,
        });
        d.add_server(HttpServer {
            host: "backup.test".into(),
            port: 8080,
            path: "/mirror".into(),
            needfree: false,
        });
        d
    }

    #[test]
    fn http_add_download_ids_and_list() {
        let mut d = dl_with_server();
        d.add_download("a.bsp", -1, false);
        d.add_download("b.wad", 100, true);
        assert_eq!(d.files[0].id, 0);
        assert_eq!(d.files[1].id, 1);
        let lines = d.list_lines();
        assert!(lines[0].contains(&("http://example.test:80//dl".to_owned() + "a.bsp")));
        assert!(lines[1].contains("(no server)") == false);
        d.reset_process_state();
        assert!(d.files.iter().all(|f| !f.process));
    }

    #[test]
    fn http_full_download_via_mocks() {
        let mut d = dl_with_server();
        d.add_download("file.bsp", -1, true);
        let mut eng = TestEngine::new();
        let mut fs = memfs();
        let mut tcp_mock = MockTcp::new();
        // Ответ одним куском: заголовок + тело (Content-Length 5 = "hello")
        tcp_mock.queue_recv(b"HTTP/1.0 200 OK\r\nContent-Length: 5\r\n\r\nhello");
        tcp_mock.queue_wouldblock();
        let mut factories: Vec<MockTcp> = vec![tcp_mock];
        // resolve hostname NB: cache пуст -> сначала Pending
        let out = d.run_step(&mut eng, &mut fs, &mut factories);
        assert_eq!(out, HttpRunOutcome::Waiting);
        // эмулируем завершение потока резолва
        d.resolve_cache.complete([93, 184, 216, 34]);
        let out = d.run_step(&mut eng, &mut fs, &mut factories);
        assert_eq!(out, HttpRunOutcome::Finished);
        assert!(d.files.is_empty());
        assert_eq!(fs.renamed.len(), 1);
        assert_eq!(fs.renamed[0].1, "downloaded/file.bsp");
        assert_eq!(eng.processed, vec![(true, "downloaded/file.bsp".to_string())]);
        assert!(eng.msgs.iter().any(|m| m.contains("Got response")));
        assert!(eng.msgs.iter().any(|m| m.contains("File size is 5")));
    }

    #[test]
    fn http_error_advances_to_next_server() {
        let mut d = dl_with_server();
        d.add_download("file.bsp", -1, false);
        let mut eng = TestEngine::new();
        let mut fs = memfs();
        let mut tcp_mock = MockTcp::new();
        tcp_mock.queue_recv(b"HTTP/1.0 404 Not Found\r\n\r\n");
        let mut factories: Vec<MockTcp> = vec![tcp_mock];
        assert_eq!(
            d.run_step(&mut eng, &mut fs, &mut factories),
            HttpRunOutcome::Waiting // resolve pending
        );
        d.resolve_cache.complete([93, 184, 216, 34]);
        let out = d.run_step(&mut eng, &mut fs, &mut factories);
        assert_eq!(out, HttpRunOutcome::NextServer);
        assert_eq!(d.files.len(), 1);
        assert_eq!(d.files[0].server_idx, Some(1));
        assert_eq!(d.files[0].state, ConnState::Free);
        assert!(eng.msgs.iter().any(|m| m.contains("Bad response")));
    }

    #[test]
    fn http_no_servers_and_cancel() {
        let mut d = HttpDownloader::new();
        d.resolver = Box::new(FakeResolver);
        d.add_download("file.bsp", -1, true);
        let mut eng = TestEngine::new();
        let mut fs = memfs();
        let mut factories: Vec<MockTcp> = vec![MockTcp::new()];
        // no server -> FreeFile(true): state==Free не даёт advance; процесс false
        let out = d.run_step(&mut eng, &mut fs, &mut factories);
        assert_eq!(out, HttpRunOutcome::FailedRemoved);
        assert_eq!(eng.processed, vec![(false, "file.bsp".to_string())]);
        assert_eq!(fs.removed.len(), 1); // autoremove=1
        // cancel
        let mut d2 = dl_with_server();
        d2.add_download("x.bsp", -1, false);
        assert!(d2.cancel_current(&mut eng, &mut fs));
        assert!(d2.files.is_empty());
    }

    #[test]
    fn http_connect_inprogress_waits_one_frame() {
        let mut d = dl_with_server();
        d.add_download("file.bsp", -1, false);
        let mut eng = TestEngine::new();
        let mut fs = memfs();
        let mut m = MockTcp::new();
        m.connect_outcome = Err(ConnectError::InProgress);
        m.queue_recv(b"HTTP/1.0 200 OK\r\nContent-Length: 0\r\n\r\n");
        // размер 0: Content-Length 0 -> size=0, не -1; downloaded(0)>=0
        // но проверка size>0 для успеха в C не пройдёт -> останется Waiting.
        let mut factories: Vec<MockTcp> = vec![m];
        assert_eq!(
            d.run_step(&mut eng, &mut fs, &mut factories),
            HttpRunOutcome::Waiting
        );
        d.resolve_cache.complete([93, 184, 216, 34]);
        let out = d.run_step(&mut eng, &mut fs, &mut factories);
        // connect InProgress -> state Connected, return Waiting (как C)
        assert_eq!(out, HttpRunOutcome::Waiting);
        assert_eq!(d.files[0].state, ConnState::Connected);
    }

    #[test]
    fn http_custom_servers_prepend_and_clear() {
        let mut d = dl_with_server();
        let mut eng = TestEngine::new();
        d.add_custom_server("http://custom.test:9000/c", &mut eng);
        assert_eq!(d.servers[0].host, "custom.test");
        assert!(d.servers[0].needfree);
        d.clear_custom_servers();
        assert_eq!(d.servers[0].host, "example.test");
        // пока есть файлы — custom не трогаем
        d.add_custom_server("http://custom.test/c", &mut eng);
        d.add_download("f.bsp", -1, false);
        d.clear_custom_servers();
        assert_eq!(d.servers[0].host, "custom.test");
        d.clear_all();
        assert_eq!(d.downloadfileid, 0);
        // fastdl.txt
        let mut d2 = HttpDownloader::new();
        let n = d2.parse_fastdl_text("// comment\nhttp://a.test/x http://b.test:81/y\r\njunk");
        assert_eq!(n, 2);
        assert_eq!(d2.servers[1].port, 81);
    }
}
