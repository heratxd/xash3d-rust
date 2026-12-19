//! Порт `xash3d/common/net_api.h` (98 строк) в standalone crate.
//!
//! Типы-зависимости из `xash3d/common/netadr.h` (`netadrtype_t`,
//! `netadr_t`/`netadr_s`) инлайнены локально в минимальном виде —
//! интегратору: dedup с настоящим `netadr.h`.
//!
//! Все сигнатуры в C полностью переносимы на `unsafe extern "C" fn`,
//! непрозрачных алиасов / заглушек нет. Поля-функции оформлены как
//! `Option<unsafe extern "C" fn(..)>`: в C указатель на функцию может
//! быть `NULL`, размер и ABI при этом не меняются (указатель — указатель).
//!
//! # Контракт безопасности (из C-оригинала)
//! - `net_response_t::response` — буфер движка: **копировать внутри
//!   колбэка**, движок освобождает его сразу после вызова.
//! - Для `NETAPI_REQUEST_SERVERLIST` тот же указатель —
//!   связный список `net_adrlist_t`.
//! - Для запросов без удалённого адреса (`NETAPI_REQUEST_SERVERLIST`)
//!   `remote_address` в `SendRequest` не нужен (в C — `NULL`).
//! - Все `*mut`-аргументы функций [`net_api_t`] вызывающий обязан
//!   передать валидными (non-null, выровненными, живыми на время вызова),
//!   кроме явно перечисленных nullable мест.

#![allow(non_camel_case_types, non_snake_case)]

use std::os::raw::{c_char, c_void};

// ---- константы из net_api.h ----
/// `NETAPI_REQUEST_SERVERLIST` — не требует remote address.
pub const NETAPI_REQUEST_SERVERLIST: i32 = 0;
/// `NETAPI_REQUEST_PING`.
pub const NETAPI_REQUEST_PING: i32 = 1;
/// `NETAPI_REQUEST_RULES`.
pub const NETAPI_REQUEST_RULES: i32 = 2;
/// `NETAPI_REQUEST_PLAYERS`.
pub const NETAPI_REQUEST_PLAYERS: i32 = 3;
/// `NETAPI_REQUEST_DETAILS`.
pub const NETAPI_REQUEST_DETAILS: i32 = 4;

/// `FNETAPI_MULTIPLE_RESPONSE (1<<0)` — не убивать request-hook после
/// первого ответа (broadcast-запросы и т.п.).
pub const FNETAPI_MULTIPLE_RESPONSE: i32 = 1 << 0;

/// `NET_SUCCESS`.
pub const NET_SUCCESS: i32 = 0;
/// `NET_ERROR_TIMEOUT (1<<0)`.
pub const NET_ERROR_TIMEOUT: i32 = 1 << 0;
/// `NET_ERROR_PROTO_UNSUPPORTED (1<<1)`.
pub const NET_ERROR_PROTO_UNSUPPORTED: i32 = 1 << 1;
/// `NET_ERROR_UNDEFINED (1<<2)`.
pub const NET_ERROR_UNDEFINED: i32 = 1 << 2;

// ---- из netadr.h (integrator: dedup) ----
/// Original C: `typedef enum { NA_UNUSED, NA_LOOPBACK, NA_BROADCAST,
/// NA_IP, NA_IPX, NA_BROADCAST_IPX } netadrtype_t;` (4 байта, repr(C)).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum netadrtype_t {
    #[default]
    NA_UNUSED = 0,
    NA_LOOPBACK = 1,
    NA_BROADCAST = 2,
    NA_IP = 3,
    NA_IPX = 4,
    NA_BROADCAST_IPX = 5,
}

/// Original C: `typedef struct netadr_s { ... } netadr_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct netadr_t {
    pub type_: netadrtype_t,
    pub ip: [u8; 4],
    pub ipx: [u8; 10],
    pub port: u16,
}
pub type netadr_s = netadr_t;

// ---- из net_api.h ----
/// Original C: `struct net_response_s;` (forward-declared);
/// полное определение — [`net_response_t`].
pub type net_response_s = net_response_t;

/// Original C: `typedef void (*net_api_response_func_t)
/// (struct net_response_s *response);`
///
/// Указатель может быть `NULL` (нет колбэка) — при передаче в
/// [`net_api_t::SendRequest`] обёрнут в `Option`.
///
/// # SAFETY
/// Вызываемый колбэк получает `response`, валидный только на время
/// вызова: поле `response` внутри — буфер движка, копировать до возврата
/// (см. [`net_response_t::response`]).
pub type net_api_response_func_t = unsafe extern "C" fn(*mut net_response_t);

/// Original C: `typedef struct net_adrlist_s { ... } net_adrlist_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct net_adrlist_t {
    pub next: *mut net_adrlist_t,
    pub remote_address: netadr_t,
}
pub type net_adrlist_s = net_adrlist_t;

/// Original C: `typedef struct net_response_s { ... } net_response_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct net_response_t {
    /// `NET_SUCCESS` or an error code.
    pub error: i32,
    /// Context ID.
    pub context: i32,
    /// Type.
    pub type_: i32,
    /// Server that is responding to the request.
    pub remote_address: netadr_t,
    /// Response RTT ping time.
    pub ping: f64,
    /// Key/Value pair string ( separated by backlash `\` characters ).
    ///
    /// WARNING: You must copy this buffer in the callback function,
    /// because it is freed by the engine right after the call!!!!
    ///
    /// ALSO: For `NETAPI_REQUEST_SERVERLIST` requests, this will be a
    /// pointer to a linked list of [`net_adrlist_t`]'s.
    pub response: *mut c_void,
}

/// Original C: `typedef struct net_status_s { ... } net_status_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct net_status_t {
    /// Connected to remote server?  1 == yes, 0 otherwise.
    pub connected: i32,
    /// Client's IP address.
    pub local_address: netadr_t,
    /// Address of remote server.
    pub remote_address: netadr_t,
    /// Packet Loss ( as a percentage ).
    pub packet_loss: i32,
    /// Latency, in seconds ( multiply by 1000.0 to get milliseconds ).
    pub latency: f64,
    /// Connection time, in seconds.
    pub connection_time: f64,
    /// Rate setting ( for incoming data ).
    pub rate: f64,
}
pub type net_status_s = net_status_t;

/// Original C: `typedef struct net_api_s { ... } net_api_t;`
///
/// Все поля — nullable C function pointers, портированы как
/// `Option<unsafe extern "C" fn(..)>` с точным сохранением сигнатур C:
///
/// - `InitNetworking: void (*)(void)`
/// - `Status: void (*)(struct net_status_s *)`
/// - `SendRequest: void (*)(int, int, int, double,
///   struct netadr_s *, net_api_response_func_t)`
/// - `CancelRequest: void (*)(int)`
/// - `CancelAllRequests: void (*)(void)`
/// - `AdrToString: char *(*)(struct netadr_s *)`
/// - `CompareAdr: int (*)(struct netadr_s *, struct netadr_s *)`
/// - `StringToAdr: int (*)(char *, struct netadr_s *)`
/// - `ValueForKey: const char *(*)(const char *, const char *)`
/// - `RemoveKey: void (*)(char *, const char *)`
/// - `SetValueForKey: void (*)(char *, const char *, const char *, int)`
///
/// # SAFETY
/// Вызов любого `Some(f)` — `unsafe`: вызывающий обязан выполнить
/// контракты C, в частности non-null/валидные живые указатели для
/// `Status.status`, `AdrToString.a`, `CompareAdr.{a,b}`,
/// `StringToAdr.{s,a}`, `ValueForKey.{s,key}`, `RemoveKey.{s,key}`,
/// `SetValueForKey.{s,key,value}`. Возвращаемый `AdrToString`/`ValueForKey`
/// указатель принадлежит движку (в C контракта владения нет — не
/// освобождать и не писать через него, кроме `s`-аргументов функций
/// `*ForKey` на стороне реализации).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct net_api_t {
    pub InitNetworking: Option<unsafe extern "C" fn()>,
    pub Status: Option<unsafe extern "C" fn(*mut net_status_t)>,
    pub SendRequest: Option<
        unsafe extern "C" fn(
            i32,
            i32,
            i32,
            f64,
            *mut netadr_s,
            Option<net_api_response_func_t>,
        ),
    >,
    pub CancelRequest: Option<unsafe extern "C" fn(i32)>,
    pub CancelAllRequests: Option<unsafe extern "C" fn()>,
    pub AdrToString: Option<unsafe extern "C" fn(*mut netadr_s) -> *mut c_char>,
    pub CompareAdr:
        Option<unsafe extern "C" fn(*mut netadr_s, *mut netadr_s) -> i32>,
    pub StringToAdr:
        Option<unsafe extern "C" fn(*mut c_char, *mut netadr_s) -> i32>,
    pub ValueForKey: Option<
        unsafe extern "C" fn(*const c_char, *const c_char) -> *const c_char,
    >,
    pub RemoveKey: Option<unsafe extern "C" fn(*mut c_char, *const c_char)>,
    pub SetValueForKey: Option<
        unsafe extern "C" fn(*mut c_char, *const c_char, *const c_char, i32),
    >,
}
pub type net_api_s = net_api_t;

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    // C sizes/offsets verified with cc (gnu17, x86_64 Linux) against the
    // real headers: netadrtype 4, netadr 20, adrlist 32, response 48,
    // status 72, api 88.

    #[test]
    fn sizes_match_c() {
        assert_eq!(size_of::<netadrtype_t>(), 4);
        assert_eq!(size_of::<netadr_t>(), 20);
        // Поля, не зависящие от разрядности указателя.
        assert_eq!(offset_of!(netadr_t, type_), 0);
        assert_eq!(offset_of!(netadr_t, ip), 4);
        assert_eq!(offset_of!(netadr_t, ipx), 8);
        assert_eq!(offset_of!(netadr_t, port), 18);
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn sizes_with_pointers_match_c64() {
        assert_eq!(size_of::<net_adrlist_t>(), 32);
        assert_eq!(size_of::<net_response_t>(), 48);
        assert_eq!(size_of::<net_status_t>(), 72);
        assert_eq!(size_of::<net_api_t>(), 88);
        assert_eq!(size_of::<*mut netadr_s>(), 8);
        assert_eq!(size_of::<net_api_response_func_t>(), 8);
        assert_eq!(size_of::<Option<unsafe extern "C" fn()>>(), 8);
        assert_eq!(size_of::<Option<net_api_response_func_t>>(), 8);
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn offsets_match_c64() {
        assert_eq!(offset_of!(net_adrlist_t, next), 0);
        assert_eq!(offset_of!(net_adrlist_t, remote_address), 8);

        assert_eq!(offset_of!(net_response_t, error), 0);
        assert_eq!(offset_of!(net_response_t, context), 4);
        assert_eq!(offset_of!(net_response_t, type_), 8);
        assert_eq!(offset_of!(net_response_t, remote_address), 12);
        assert_eq!(offset_of!(net_response_t, ping), 32);
        assert_eq!(offset_of!(net_response_t, response), 40);

        assert_eq!(offset_of!(net_status_t, connected), 0);
        assert_eq!(offset_of!(net_status_t, local_address), 4);
        assert_eq!(offset_of!(net_status_t, remote_address), 24);
        assert_eq!(offset_of!(net_status_t, packet_loss), 44);
        assert_eq!(offset_of!(net_status_t, latency), 48);
        assert_eq!(offset_of!(net_status_t, connection_time), 56);
        assert_eq!(offset_of!(net_status_t, rate), 64);

        assert_eq!(offset_of!(net_api_t, InitNetworking), 0);
        assert_eq!(offset_of!(net_api_t, Status), 8);
        assert_eq!(offset_of!(net_api_t, SendRequest), 16);
        assert_eq!(offset_of!(net_api_t, CancelRequest), 24);
        assert_eq!(offset_of!(net_api_t, CancelAllRequests), 32);
        assert_eq!(offset_of!(net_api_t, AdrToString), 40);
        assert_eq!(offset_of!(net_api_t, CompareAdr), 48);
        assert_eq!(offset_of!(net_api_t, StringToAdr), 56);
        assert_eq!(offset_of!(net_api_t, ValueForKey), 64);
        assert_eq!(offset_of!(net_api_t, RemoveKey), 72);
        assert_eq!(offset_of!(net_api_t, SetValueForKey), 80);
    }

    #[test]
    fn constants_match_c() {
        assert_eq!(NETAPI_REQUEST_SERVERLIST, 0);
        assert_eq!(NETAPI_REQUEST_PING, 1);
        assert_eq!(NETAPI_REQUEST_RULES, 2);
        assert_eq!(NETAPI_REQUEST_PLAYERS, 3);
        assert_eq!(NETAPI_REQUEST_DETAILS, 4);
        assert_eq!(FNETAPI_MULTIPLE_RESPONSE, 1 << 0);
        assert_eq!(NET_SUCCESS, 0);
        assert_eq!(NET_ERROR_TIMEOUT, 1 << 0);
        assert_eq!(NET_ERROR_PROTO_UNSUPPORTED, 1 << 1);
        assert_eq!(NET_ERROR_UNDEFINED, 1 << 2);
    }

    #[test]
    fn netadrtype_values_match_c_enum() {
        assert_eq!(netadrtype_t::NA_UNUSED as i32, 0);
        assert_eq!(netadrtype_t::NA_LOOPBACK as i32, 1);
        assert_eq!(netadrtype_t::NA_BROADCAST as i32, 2);
        assert_eq!(netadrtype_t::NA_IP as i32, 3);
        assert_eq!(netadrtype_t::NA_IPX as i32, 4);
        assert_eq!(netadrtype_t::NA_BROADCAST_IPX as i32, 5);
        assert_eq!(netadrtype_t::default(), netadrtype_t::NA_UNUSED);
    }

    #[test]
    fn defaults_smoke() {
        let api = net_api_t::default();
        assert!(api.InitNetworking.is_none());
        assert!(api.Status.is_none());
        assert!(api.SendRequest.is_none());
        assert!(api.CancelRequest.is_none());
        assert!(api.CancelAllRequests.is_none());
        assert!(api.AdrToString.is_none());
        assert!(api.CompareAdr.is_none());
        assert!(api.StringToAdr.is_none());
        assert!(api.ValueForKey.is_none());
        assert!(api.RemoveKey.is_none());
        assert!(api.SetValueForKey.is_none());

        let mut adr = netadr_t::default();
        assert_eq!(adr.type_, netadrtype_t::NA_UNUSED);
        adr.type_ = netadrtype_t::NA_IP;
        adr.ip = [127, 0, 0, 1];
        adr.port = 27015;
        assert_eq!((adr.ip[0], adr.port), (127, 27015));

        let resp = net_response_t::default();
        assert_eq!(resp.error, NET_SUCCESS);
        assert!(resp.response.is_null());

        let st = net_status_t::default();
        assert_eq!(st.connected, 0);
        assert_eq!(st.latency, 0.0);
    }

    #[test]
    fn adrlist_linkage() {
        let mut tail = net_adrlist_t::default();
        tail.remote_address.ip = [10, 0, 0, 2];
        let mut head = net_adrlist_t::default();
        head.next = &mut tail;
        head.remote_address.ip = [10, 0, 0, 1];
        // SAFETY: оба узла живут до конца теста, указатель head.next
        // установлен на валидный &mut tail выше.
        unsafe {
            assert_eq!((*head.next).remote_address.ip[3], 2);
            (*head.next).remote_address.ip[3] = 7;
            assert_eq!(tail.remote_address.ip[3], 7);
        }
    }
}
